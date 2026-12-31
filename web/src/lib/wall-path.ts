import {
  area,
  edges,
  inside,
  newId,
  normalize,
  round,
  THICKEST,
  THIN,
  type PlanRoom,
  type Point,
  type Wall,
} from "@/lib/home-plan"

// A wall, or a limit without a wall, traced in a room from one place to another: straight along the
// plan, with corners. It ends on the first wall it meets.

/** What is traced so far: its corners, in one room. */
export type Path = {
  points: Point[]
  room: PlanRoom
  /** Its two ends are on the outline of the room. */
  from: boolean
  to: boolean
}

/** A wall is met from this near. */
const NEAR = 0.3
/** A line is taken as the middle of the end of a wall, or as a corner, from this near. */
const ALIGNED = 0.15

/** Where the outline is crossed by a line along `ax`, at `c` on the other axis. */
function crossings(poly: Point[], ax: 0 | 1, c: number): number[] {
  return edges(poly).flatMap(([p, q]) => {
    const [u, v] = [p[1 - ax], q[1 - ax]]
    if (u === v || c < Math.min(u, v) || c > Math.max(u, v)) return []
    return [round(p[ax] + ((q[ax] - p[ax]) * (c - u)) / (v - u))]
  })
}

/** The line one means: the middle of the end of a wall, a corner, or every 10 cm. */
function lineNear(rooms: PlanRoom[], ax: 0 | 1, near: Point, far: Point) {
  const [lo, hi] = [near[ax], far[ax]].sort((a, b) => a - b)
  const v = near[1 - ax]
  const sides = rooms
    .flatMap((r) => edges(r.poly))
    .filter(([p, q]) =>
      [p, q].some((x) => x[ax] > lo - NEAR && x[ax] < hi + NEAR)
    )
  const ends = sides.flatMap(([p, q]) =>
    p[ax] === q[ax] && Math.abs(p[1 - ax] - q[1 - ax]) <= THICKEST
      ? [(p[1 - ax] + q[1 - ax]) / 2]
      : []
  )
  const closest = (list: number[]) =>
    list
      .filter((c) => Math.abs(c - v) < ALIGNED)
      .sort((a, b) => Math.abs(a - v) - Math.abs(b - v))[0]
  return round(
    closest(ends) ??
      closest(sides.flat().map((p) => p[1 - ax])) ??
      round(v, 0.1)
  )
}

const crosses = (points: Point[], a: Point, b: Point) =>
  points.slice(1, -1).some((q, i) => {
    const p = points[i]
    const over = (k: 0 | 1) =>
      Math.min(p[k], q[k]) <= Math.max(a[k], b[k]) &&
      Math.max(p[k], q[k]) >= Math.min(a[k], b[k])
    return over(0) && over(1)
  })

/** The path gone on to a place, none where it would leave the room. `begun`: where it starts, or the
 * path so far. */
export function pathTo(
  rooms: PlanRoom[],
  begun: Point | Path,
  to: Point
): Path | null {
  const path = "points" in begun ? begun : null
  const start = path ? path.points.at(-1)! : (begun as Point)
  const [dx, dy] = [Math.abs(to[0] - start[0]), Math.abs(to[1] - start[1])]
  const ax: 0 | 1 = dx >= dy ? 0 : 1
  if (Math.max(dx, dy) < 0.05) return null
  const way = Math.sign(to[ax] - start[ax])
  const c = path ? start[1 - ax] : lineNear(rooms, ax, start, to)
  const at = (v: number): Point => (ax ? [c, v] : [v, c])
  const ahead = (v: number) => (v - start[ax]) * way

  let best: { path: Path; off: number } | null = null
  for (const room of path ? [path.room] : rooms) {
    const met = crossings(room.poly, ax, c)
    // A wall has two faces: the one whose room is on this way.
    const froms = path
      ? [{ v: start[ax], on: path.points.length === 1 && path.from }]
      : [
          ...met
            .filter((v) => Math.abs(ahead(v)) <= NEAR + 0.05)
            .map((v) => ({ v, on: true })),
          { v: round(start[ax], 0.1), on: false },
        ]
    for (const { v: from, on } of froms) {
      if (!inside(room.poly, at(from + way * 0.015))) continue
      const wall = met
        .filter((v) => (v - from) * way > 0.02)
        .sort((a, b) => (a - b) * way)[0]
      if (wall === undefined) continue
      const left = (wall - to[ax]) * way
      const end = left < NEAR ? wall : round(to[ax], 0.1)
      if ((end - from) * way < 0.05) continue
      const points = path ? path.points : [at(from)]
      if (crosses(points, at(from), at(end))) continue
      const off = Math.abs(ahead(from)) + (on || path ? 0 : NEAR + 0.1)
      if (!best || off < best.off)
        best = {
          off,
          path: {
            room,
            points: [...points, at(end)],
            from: path ? path.from : on,
            to: end === wall,
          },
        }
    }
  }
  return best?.path ?? null
}

/** The outline from one of its places to another, the way it turns. */
function along(poly: Point[], a: Point, b: Point): Point[] | null {
  const spot = (p: Point) => {
    let found: { i: number; k: number; d: number } | null = null
    edges(poly).forEach(([s, t], i) => {
      const l = (t[0] - s[0]) ** 2 + (t[1] - s[1]) ** 2
      if (!l) return
      const k = Math.max(
        0,
        Math.min(
          1,
          ((p[0] - s[0]) * (t[0] - s[0]) + (p[1] - s[1]) * (t[1] - s[1])) / l
        )
      )
      const d = Math.hypot(
        s[0] + k * (t[0] - s[0]) - p[0],
        s[1] + k * (t[1] - s[1]) - p[1]
      )
      if (d < 0.02 && (!found || d < found.d - 1e-6)) found = { i, k, d }
    })
    return found as { i: number; k: number; d: number } | null
  }
  const [s, t] = [spot(a), spot(b)]
  if (!s || !t) return null
  const n = poly.length
  const steps = s.i === t.i && t.k >= s.k ? 0 : (t.i - s.i + n) % n || n
  return [
    a,
    ...Array.from({ length: steps }, (_, j) => poly[(s.i + 1 + j) % n]),
    b,
  ]
}

/** The path moved aside, its corners kept square. */
function beside(points: Point[], by: number): Point[] {
  const turn = (i: number): Point => {
    const [p, q] = [points[i], points[i + 1]]
    const l = Math.hypot(q[0] - p[0], q[1] - p[1])
    return [(-(q[1] - p[1]) / l) * by, ((q[0] - p[0]) / l) * by]
  }
  return points.map((p, i) => {
    const before = i > 0 ? turn(i - 1) : null
    const after = i + 1 < points.length ? turn(i) : null
    // Straight on: once only.
    const straight =
      before && after && before[0] === after[0] && before[1] === after[1]
    const [x, y] = straight || !after ? before! : after
    const [u, v] = before && after && !straight ? before : [0, 0]
    return [round(p[0] + x + u), round(p[1] + y + v)]
  })
}

/**
 * The outlines the room has once the path is a line of its walls: two when it goes from wall to wall,
 * one when it stops in the room. `free`: it has no end on a wall, `tight`: too near a corner.
 */
export function traced(path: Path): Point[][] | "free" | "tight" {
  if (!path.from && !path.to) return "free"
  const { poly } = path.room
  const points = path.from ? path.points : [...path.points].reverse()
  const [a, b] = [points[0], points.at(-1)!]
  if (path.from && path.to) {
    const [one, two] = [along(poly, a, b), along(poly, b, a)]
    if (!one || !two) return "tight"
    const back = [...points].reverse()
    return [
      [...one, ...back.slice(1, -1)],
      [...two, ...points.slice(1, -1)],
    ]
  }
  const [left, right] = [beside(points, THIN), beside(points, -THIN)]
  // Around the room, all but what is between the two sides of the wall.
  const ways = [
    [left, right],
    [right, left],
  ].flatMap(([s, t]) => {
    const around = along(poly, s[0], t[0])
    return around ? [[...around, ...t.slice(1), ...s.slice(1).reverse()]] : []
  })
  const whole = area(poly)
  const made = ways.find((p) => area(p) < whole && area(p) > whole * 0.5)
  return made ? [made] : "tight"
}

/** The way the end of a wall that stops in a room looks; none for another wall. */
export function endOf(rooms: PlanRoom[], w: Wall): 1 | -1 | null {
  if (w.b - w.a > THICKEST || w.rooms.length !== 1) return null
  const [r] = w.rooms
  const has = (poly: Point[], v: number, along: number) =>
    inside(poly, w.ax ? [v, along] : [along, v])
  const m = (w.a + w.b) / 2
  for (const way of [1, -1] as const) {
    const front = w.c + way * 0.01
    const taken = rooms.some((x) => x.id !== r.id && has(x.poly, front, m))
    const beside = [w.a - 0.02, w.b + 0.02].every((v) =>
      has(r.poly, w.c - way * 0.02, v)
    )
    if (has(r.poly, front, m) && beside && !taken) return way
  }
  return null
}

/** How far the end of a wall is from the wall across, this way. */
export function reachOf(w: Wall, way: 1 | -1): number | null {
  const all = edges(w.rooms[0].poly).flatMap(([p, q]) => {
    const c = p[1 - w.ax]
    const over =
      Math.min(w.b, Math.max(p[w.ax], q[w.ax])) -
      Math.max(w.a, Math.min(p[w.ax], q[w.ax]))
    const off = (c - w.c) * way
    return c === q[1 - w.ax] && over > 0.01 && off > 0.001 ? [off] : []
  })
  return all.length ? Math.min(...all) : null
}

/** The rooms whose outline touches itself, made one for each side: a wall was closed. */
export function parted(rooms: PlanRoom[], name: string): PlanRoom[] {
  return normalize(rooms).flatMap((r) => {
    const all = edges(r.poly)
    const key = (p: Point, q: Point) => `${p}|${q}`
    const known = new Set(all.map(([p, q]) => key(p, q)))
    const left = all.filter(([p, q]) => !known.has(key(q, p)))
    if (left.length === all.length) return [r]
    const loops: Point[][] = []
    while (left.length) {
      const [first] = left.splice(0, 1)
      const loop = [first[0]]
      let end = first[1]
      while (end[0] !== loop[0][0] || end[1] !== loop[0][1]) {
        const i = left.findIndex(([p]) => p[0] === end[0] && p[1] === end[1])
        if (i < 0) return [r]
        loop.push(end)
        end = left.splice(i, 1)[0][1]
      }
      if (area(loop) > 0.05) loops.push(loop)
    }
    return named(r, loops, name)
  })
}

/** A room as these outlines: the largest keeps its name, its link and its settings. */
export function named(r: PlanRoom, polys: Point[][], name: string): PlanRoom[] {
  const [first, ...rest] = [...polys].sort((a, b) => area(b) - area(a))
  return [
    { ...r, poly: first },
    ...rest.map((poly) => ({
      id: newId("r"),
      name,
      poly,
      cover: r.cover,
      ...(r.out && { out: true }),
      ...(r.floor && { floor: r.floor }),
    })),
  ]
}
