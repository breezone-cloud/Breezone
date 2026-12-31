import {
  SLID,
  boxOf,
  buildingBox,
  buildingCentre,
  indoor,
  inside,
  middle,
  ONE_LINE,
  openingHeights,
  heldOpenings,
  stretchGaps,
  rectangle,
  round,
  stand,
  type Box,
  type PlanBuilding,
  type PlanLevel,
  type PlanOpening,
  type PlanRoom,
  type Point,
} from "@/lib/home-plan"
import { eachTriangle, type Part } from "@/lib/model-import"

// The walls of an imported floor once they are changed on its plan. The plan keeps the outlines its
// model was made with (`PlanLevel.built`): where they differ from the rooms, the model is cut out
// and the walls are drawn again; everywhere else it stays as its file draws it.

type Built = NonNullable<PlanLevel["built"]>

/** Two faces further apart are not those of one wall. */
export const THICKEST = 0.6
/** Half a wall drawn between two rooms that share a line. */
const HALF = 0.06
/** The outlines are read this near to the faces of the walls. */
const NEAR = 0.05
/** What is over it stands on the floor. */
const GROUND = 0.004
/** What is under a wall is not further from the floor. */
const SOLE = 0.02

/** The outlines its model was made with, once the floor becomes `next`: what is only traced or
 * erased on the plan changes nothing in the model. */
export function builtAfter(
  level: PlanLevel,
  next: Pick<PlanLevel, "rooms" | "openings">
): Built | undefined {
  if (!level.model) return undefined
  const before = level.built ?? {
    rooms: indoor(level).map((r) => r.poly),
    openings: level.openings.filter((o) => o.off !== undefined),
  }
  const [old, now] = [indoor(level), indoor({ ...level, ...next })]
  const holds = (rooms: PlanRoom[], p: Point) =>
    rooms.some((r) => inside(r.poly, p))
  const ids = new Set(old.map((r) => r.id))
  const kept = new Set(now.map((r) => r.id))
  const erased = old.filter(
    (r) => !kept.has(r.id) && !holds(now, middle(r.poly))
  )
  const traced = now.filter(
    (r) => !ids.has(r.id) && !holds(old, middle(r.poly))
  )
  if (!erased.length && !traced.length) return before
  return {
    ...before,
    rooms: [
      ...before.rooms.filter((poly) => !holds(erased, middle(poly))),
      ...traced.map((r) => r.poly),
    ],
  }
}

/** The building with its only room of this size: its doors follow the walls. */
export function resized(b: PlanBuilding, w: number, d: number): PlanBuilding {
  const box = buildingBox(b)
  const [l] = b.levels
  const [x1, y1] = [round(box.x0 + w), round(box.y0 + d)]
  const rooms = [{ ...l.rooms[0], poly: rectangle(box.x0, box.y0, x1, y1) }]
  const [wide, deep] = [
    { ax: 1 as const, c: box.x1, a: box.y0, b: box.y1 },
    { ax: 0 as const, c: box.y1, a: box.x0, b: box.x1 },
  ]
  const openings = heldOpenings(
    rooms,
    stretchGaps(stretchGaps(l.openings, wide, x1), deep, y1).map((o) =>
      o.axis === "x" && o.at === box.y1
        ? { ...o, at: y1 }
        : o.axis === "y" && o.at === box.x1
          ? { ...o, at: x1 }
          : o
    )
  )
  // The walls of an imported one are drawn again where they go.
  const built = builtAfter(l, { rooms, openings })
  return stand(
    { ...b, levels: [{ ...l, rooms, openings, built }] },
    buildingCentre(b)
  )
}

type Erased = NonNullable<Built["erased"]>[number]

/** The most a floor may hold (`MAX_OPENINGS` in `server/src/home_plan.rs`). */
const MOST_ERASED = 200

/** With one more part erased, without those it covers; null: too many already. */
export function erasedWith(erased: Erased[], box: Erased): Erased[] | null {
  const kept = erased.filter(
    ([x0, y0, x1, y1]) =>
      x0 < box[0] || y0 < box[1] || x1 > box[2] || y1 > box[3]
  )
  return kept.length < MOST_ERASED ? [...kept, box] : null
}

// ---------- The walls around the rooms ----------

/** A side of a room, from corner to corner. */
type Side = { p: Point; q: Point; room: number }

/** What a wall covers beyond the side of a room. */
type Band = Box & {
  /** 0: from left to right, 1: from back to front; none: slanted, or a corner. */
  ax: 0 | 1 | null
  c: number
  /** A slanted one. */
  poly?: Point[]
  /** Between two rooms that share a line: over both. */
  shared?: boolean
}

function sidesOf(polys: Point[][]): Side[] {
  return polys.flatMap((poly, room) => {
    const corners = poly.filter((p, i) => {
      const a = poly.at(i - 1)!
      const b = poly[(i + 1) % poly.length]
      return (
        Math.abs(
          (p[0] - a[0]) * (b[1] - p[1]) - (p[1] - a[1]) * (b[0] - p[0])
        ) > 1e-6
      )
    })
    const area = corners.reduce((s, a, i) => {
      const b = corners[(i + 1) % corners.length]
      return s + a[0] * b[1] - b[0] * a[1]
    }, 0)
    const line = area < 0 ? [...corners].reverse() : corners
    return line.map((p, i) => ({ p, q: line[(i + 1) % line.length], room }))
  })
}

/** 0 or 1 when it goes along the plan; where it is; towards the outside of its room. */
const lineOf = ({ p, q }: Side) => {
  const ax = p[1] === q[1] ? 0 : p[0] === q[0] ? 1 : null
  if (ax === null) return null
  return {
    ax: ax as 0 | 1,
    c: p[1 - ax],
    a: Math.min(p[ax], q[ax]),
    b: Math.max(p[ax], q[ax]),
    out: ax ? Math.sign(q[1] - p[1]) : -Math.sign(q[0] - p[0]),
  }
}
type Line = NonNullable<ReturnType<typeof lineOf>>

const strip = (l: Line, a: number, b: number, thick: number): Box => {
  const [c0, c1] = [
    Math.min(l.c, l.c + l.out * thick),
    Math.max(l.c, l.c + l.out * thick),
  ]
  return l.ax
    ? { x0: c0, x1: c1, y0: a, y1: b }
    : { x0: a, x1: b, y0: c0, y1: c1 }
}

/** The walls around rooms; `outer`: how thick is one that no other room is behind. */
function bandsOf(sides: Side[], outer: (l: Line) => number): Band[] {
  const lines = sides.map(lineOf)
  const bands: Band[] = []
  /** How thick each side is at its two ends. */
  const ends = new Map<Side, [number, number]>()
  sides.forEach((s, i) => {
    const l = lines[i]
    if (!l) {
      const [dx, dy] = [s.q[0] - s.p[0], s.q[1] - s.p[1]]
      const len = Math.hypot(dx, dy) || 1
      const t = HALF * 2
      const [nx, ny] = [(dy / len) * t, (-dx / len) * t]
      const poly: Point[] = [
        s.p,
        s.q,
        [s.q[0] + nx, s.q[1] + ny],
        [s.p[0] + nx, s.p[1] + ny],
      ]
      bands.push({ ...boxOf(poly)!, ax: null, c: 0, poly })
      ends.set(s, [t, t])
      return
    }
    const facing = lines.flatMap((o, k) => {
      const gap = o ? (o.c - l.c) * l.out : -1
      const faces =
        o &&
        (sides[k].room !== s.room || gap < ONE_LINE) &&
        o.ax === l.ax &&
        o.out === -l.out &&
        gap >= 0 &&
        gap <= THICKEST &&
        o.a < l.b &&
        o.b > l.a
      return faces ? [{ a: o.a, b: o.b, gap }] : []
    })
    const cuts = [...new Set([l.a, l.b, ...facing.flatMap((f) => [f.a, f.b])])]
      .filter((v) => v >= l.a && v <= l.b)
      .sort((x, y) => x - y)
    const own = outer(l)
    const thick = cuts.slice(1).map((b, k) => {
      const m = (cuts[k] + b) / 2
      const gaps = facing.filter((f) => f.a < m && f.b > m).map((f) => f.gap)
      const gap = gaps.length ? Math.min(...gaps) : null
      const shared = gap !== null && gap < ONE_LINE
      const t = shared ? HALF : (gap ?? own)
      bands.push({
        ...strip(l, cuts[k], b, t),
        ax: l.ax,
        c: l.c,
        ...(shared && { shared }),
      })
      return t
    })
    const [first, last] = [thick[0], thick.at(-1)!]
    ends.set(s, s.p[l.ax] < s.q[l.ax] ? [first, last] : [last, first])
  })
  sides.forEach((s, i) => {
    const next = sides.find((o) => o.room === s.room && o.p === s.q)
    const [l, m] = [lines[i], next && lines[sides.indexOf(next)]]
    if (!next || !l || !m || l.ax === m.ax) return
    // Only where the wall turns around the corner of its room.
    const turns =
      (s.q[0] - s.p[0]) * (next.q[1] - next.p[1]) -
        (s.q[1] - s.p[1]) * (next.q[0] - next.p[0]) >
      0
    if (turns)
      bands.push({
        ...cornerOf(s.q, l, ends.get(s)![1], m, ends.get(next)![0]),
        ax: null,
        c: 0,
      })
  })
  return bands
}

function cornerOf([x, y]: Point, l: Line, t: number, m: Line, u: number): Box {
  // The one that goes from back to front is beside the corner, the other over or under it.
  const [beside, over] = l.ax ? [l.out * t, m.out * u] : [m.out * u, l.out * t]
  return {
    x0: Math.min(x, x + beside),
    x1: Math.max(x, x + beside),
    y0: Math.min(y, y + over),
    y1: Math.max(y, y + over),
  }
}

/** The walls that are where they were. */
function keptBands(before: Side[], after: Side[]): Band[] {
  const at = (p: Point) => p.join()
  const corners = new Set(after.map((s) => at(s.p)))
  const kept: Band[] = []
  const same = new Set<string>()
  for (const s of before) {
    const l = lineOf(s)
    for (const o of after) {
      const m = lineOf(o)
      if (!l || !m) {
        if (!l && !m && at(s.p) === at(o.p) && at(s.q) === at(o.q)) {
          const [dx, dy] = [s.q[0] - s.p[0], s.q[1] - s.p[1]]
          const len = Math.hypot(dx, dy) || 1
          const [nx, ny] = [(dy / len) * THICKEST, (-dx / len) * THICKEST]
          const poly: Point[] = [
            s.p,
            s.q,
            [s.q[0] + nx, s.q[1] + ny],
            [s.p[0] + nx, s.p[1] + ny],
          ]
          kept.push({ ...boxOf(poly)!, ax: null, c: 0, poly })
        }
        continue
      }
      if (l.ax !== m.ax || l.c !== m.c || l.out !== m.out) continue
      // An end that moved leaves its mark on the wall beside it.
      const end = (v: number, by: number) => {
        const p: Point = l.ax ? [l.c, v] : [v, l.c]
        const whole =
          [s.p, s.q].some((c) => at(c) === at(p)) && corners.has(at(p))
        return whole ? v : v + by
      }
      const a = end(Math.max(l.a, m.a), NEAR)
      const b = end(Math.min(l.b, m.b), -NEAR)
      if (b - a > 0.001)
        kept.push({ ...strip(l, a, b, THICKEST), ax: l.ax, c: l.c })
    }
    if (l && corners.has(at(s.q))) same.add(at(s.q))
  }
  // The corners whose two walls did not turn otherwise.
  for (const list of [before])
    for (const s of list) {
      const next = list.find((o) => o.room === s.room && o.p === s.q)
      const [l, m] = [lineOf(s), next && lineOf(next)]
      if (!l || !m || l.ax === m.ax || !same.has(at(s.q))) continue
      const still = after.some(
        (o) =>
          at(o.q) === at(s.q) &&
          lineOf(o)?.ax === l.ax &&
          lineOf(o)?.out === l.out
      )
      if (still)
        kept.push({
          ...cornerOf(s.q, l, THICKEST, m, THICKEST),
          ax: null,
          c: 0,
        })
    }
  return kept
}

const has = (b: Box, x: number, y: number) =>
  x > b.x0 && x < b.x1 && y > b.y0 && y < b.y1

const within = (b: Band, x: number, y: number) =>
  has(b, x, y) && (!b.poly || inside(b.poly, [x, y]))

// ---------- What the model says of its walls ----------

/** The face of the outer walls, from the side of their room. */
function measured(shell: Part[], sides: Side[]) {
  const lines = sides.flatMap((s) => lineOf(s) ?? [])
  const found = lines.map(() => new Map<number, number>())
  eachTriangle(
    shell.filter((p) => p.opacity >= 0.9),
    ({ a, b, c, normal, area }) => {
      const ax =
        Math.abs(normal.z) > 0.98 ? 0 : Math.abs(normal.x) > 0.98 ? 1 : null
      if (ax === null) return
      const [at, towards] = ax ? [a.x, normal.x] : [a.z, normal.z]
      const along = [a, b, c].map((p) => (ax ? p.z : p.x))
      const [lo, hi] = [Math.min(...along), Math.max(...along)]
      lines.forEach((l, i) => {
        const off = (at - l.c) * l.out
        if (l.ax !== ax || towards * l.out < 0 || off < 0.04 || off > THICKEST)
          return
        const over = Math.min(hi, l.b) - Math.max(lo, l.a)
        if (over <= 0) return
        const bin = Math.round(off * 100)
        const share = area * Math.min(1, over / Math.max(0.01, hi - lo))
        found[i].set(bin, (found[i].get(bin) ?? 0) + share)
      })
    }
  )
  const most = (bins: Map<number, number>) => {
    const [best] = [...bins].sort((p, q) => q[1] - p[1])
    return best && best[1] > 0.3 ? best[0] / 100 : null
  }
  const all = new Map<number, number>()
  for (const bins of found)
    for (const [k, v] of bins) all.set(k, (all.get(k) ?? 0) + v)
  const usual = most(all) ?? 0.2
  const own = new Map(
    lines.map((l, i) => [[l.ax, l.c, l.a, l.out].join(), most(found[i])])
  )
  return {
    usual,
    of: (l: Line) => own.get([l.ax, l.c, l.a, l.out].join()) ?? usual,
  }
}

/** The colour most of its walls, or of its floor, have. */
function colourOf(shell: Part[], floor: boolean, otherwise: string) {
  let best = { color: otherwise, area: 0 }
  for (const p of shell) {
    if (p.opacity < 0.9) continue
    let sum = 0
    eachTriangle([p], ({ a, normal, area }) => {
      if (
        floor
          ? normal.y > 0.95 && Math.abs(a.y) < 0.1
          : Math.abs(normal.y) < 0.1
      )
        sum += area
    })
    if (sum > best.area) best = { color: p.color, area: sum }
  }
  return best.color
}

// ---------- The model cut out, the walls drawn ----------

type Solid = Box & { z0: number; z1: number }

/** The triangles without what is in these boxes, nor the underside of what stood there. */
export function carved(p: Part, boxes: Solid[]): Part {
  const wide = p.uv ? 8 : 6
  type V = number[]
  const out: V[] = []
  let whole = true
  const planes = (b: Solid): ((v: V) => number)[] => [
    (v) => b.x0 - v[0],
    (v) => v[0] - b.x1,
    (v) => b.y0 - v[2],
    (v) => v[2] - b.y1,
    (v) => b.z0 - v[1],
    (v) => v[1] - b.z1,
  ]
  const sides = boxes.map(planes)
  const deeper = boxes.map((b) => planes({ ...b, z0: b.z0 - 2 * SOLE }))
  /** Turned down, on the floor: under a wall. */
  const under = (face: V[]) =>
    face.every((v) => v[4] < -0.9 && Math.abs(v[1]) < SOLE)
  /** The part of a face on one side of a plane. */
  const half = (poly: V[], d: number[], s: 1 | -1) =>
    poly.flatMap((v, i) => {
      const k = (i + 1) % poly.length
      const [a, b] = [d[i] * s, d[k] * s]
      const kept = a >= 0 ? [v] : []
      if ((a > 0 && b < 0) || (a < 0 && b > 0))
        kept.push(v.map((x, j) => x + (poly[k][j] - x) * (a / (a - b))))
      return kept
    })
  for (let i = 0; i * 3 < p.position.length; i += 3) {
    let faces: V[][] = [
      [i, i + 1, i + 2].map((k) => [
        ...p.position.subarray(k * 3, k * 3 + 3),
        ...p.normal.subarray(k * 3, k * 3 + 3),
        ...(p.uv?.subarray(k * 2, k * 2 + 2) ?? []),
      ]),
    ]
    for (const own of under(faces[0]) ? deeper : sides) {
      const left: V[][] = []
      for (const face of faces) {
        // Entirely beside the box.
        if (own.some((f) => face.every((v) => f(v) >= 0))) {
          left.push(face)
          continue
        }
        whole = false
        let rest = face
        for (const f of own) {
          const d = rest.map(f)
          if (d.every((v) => v <= 0)) continue
          const beside = half(rest, d, 1)
          if (beside.length > 2) left.push(beside)
          rest = half(rest, d, -1)
          if (rest.length < 3) break
        }
      }
      faces = left
      if (!faces.length) break
    }
    for (const f of faces)
      for (let j = 2; j < f.length; j++) out.push(f[0], f[j - 1], f[j])
  }
  if (whole) return p
  const take = (from: number, n: number) => {
    const list = new Float32Array(out.length * n)
    out.forEach((v, i) => {
      for (let k = 0; k < n; k++) list[i * n + k] = v[from + k]
    })
    return list
  }
  return {
    ...p,
    position: take(0, 3),
    normal: take(3, 3),
    uv: wide === 8 ? take(6, 2) : null,
  }
}

/** Boxes as the triangles of one material. */
export function blocks(boxes: Solid[], color: string, opacity = 1): Part {
  const position: number[] = []
  const normal: number[] = []
  for (const b of boxes) {
    const lo = [b.x0, b.z0, b.y0]
    const hi = [b.x1, b.z1, b.y1]
    for (const k of [0, 1, 2])
      for (const s of [-1, 1]) {
        const [u, v] = [(k + 1) % 3, (k + 2) % 3]
        const corner = (a: boolean, c: boolean) => {
          const p = [0, 0, 0]
          p[k] = s > 0 ? hi[k] : lo[k]
          p[u] = a ? hi[u] : lo[u]
          p[v] = c ? hi[v] : lo[v]
          return p
        }
        const ring = [
          corner(false, false),
          corner(true, false),
          corner(true, true),
          corner(false, true),
        ]
        if (s < 0) ring.reverse()
        for (const i of [0, 1, 2, 0, 2, 3]) {
          position.push(...ring[i])
          normal.push(...[0, 1, 2].map((j) => (j === k ? s : 0)))
        }
      }
  }
  return {
    color,
    opacity,
    map: null,
    position: new Float32Array(position),
    normal: new Float32Array(normal),
    uv: null,
  }
}

export type Reshaped = {
  shell: Part[]
  /** The walls and floors drawn anew. */
  walls: Part[]
  /** The windows and doors in them. */
  fittings: Part[]
  /** What closes those when they are hidden. */
  plugs: Part[]
}

const GLASS = "#9fd0ff"
const FRAME = "#3c4568"
const LEAF = "#c3a27c"

const placeOf = (o: PlanOpening) =>
  [o.kind, o.axis, o.at, o.from, o.w, !!o.slide, ...openingHeights(o)].join()

/** The shell of a floor with the walls of its plan; none when they are those of its file. */
export function reshaped(file: Part[], level: PlanLevel): Reshaped | null {
  const { built } = level
  if (!built) return null
  const rubbed = (built.erased ?? []).map(([x0, y0, x1, y1]): Solid => ({
    x0,
    y0,
    x1,
    y1,
    z0: GROUND,
    z1: 100,
  }))
  const shell = rubbed.length
    ? file.map((p) => carved(p, rubbed)).filter((p) => p.position.length > 0)
    : file
  const known = new Set(built.openings.map(placeOf))
  const now = new Set(level.openings.map(placeOf))
  const added = level.openings.filter((o) => !known.has(placeOf(o)))
  const gone = built.openings.filter((o) => !now.has(placeOf(o)))
  const rooms = indoor(level).map((r) => r.poly)
  const [before, after] = [sidesOf(built.rooms), sidesOf(rooms)]
  const key = (s: Side) => `${s.p}|${s.q}`
  const [was, is] = [new Set(before.map(key)), new Set(after.map(key))]
  const moved = [
    ...before.filter((s) => !is.has(key(s))),
    ...after.filter((s) => !was.has(key(s))),
  ]
  const ground = (boxes: Box[]) =>
    boxes.length
      ? [
          blocks(
            // Just under the floor of the file: seen where it has none.
            boxes.map((b) => ({ ...b, z0: -0.14, z1: -0.004 })),
            colourOf(file, true, "#8d95a8")
          ),
        ]
      : []
  if (!moved.length && !added.length && !gone.length)
    return rubbed.length
      ? { shell, walls: ground(rubbed), fittings: [], plugs: [] }
      : null

  const thick = measured(file, before)
  // Nothing changes further than a wall away.
  const span = boxOf([
    ...moved.flatMap((s) => [s.p, s.q]),
    ...[...added, ...gone].flatMap((o): Point[] =>
      o.axis === "x"
        ? [
            [o.from, o.at],
            [o.from + o.w, o.at],
          ]
        : [
            [o.at, o.from],
            [o.at, o.from + o.w],
          ]
    ),
  ])!
  const near = {
    x0: span.x0 - 2 * THICKEST,
    y0: span.y0 - 2 * THICKEST,
    x1: span.x1 + 2 * THICKEST,
    y1: span.y1 + 2 * THICKEST,
  }
  const beside = (b: Box) =>
    b.x0 < near.x1 && b.x1 > near.x0 && b.y0 < near.y1 && b.y1 > near.y0
  const old = bandsOf(before, thick.of).filter(beside)
  const walls = bandsOf(after, thick.of).filter(beside)
  const kept = keptBands(before, after).filter(beside)
  const margins = old
    .filter((b) => !b.poly)
    .map((b) => ({
      x0: b.x0 - NEAR,
      y0: b.y0 - NEAR,
      x1: b.x1 + NEAR,
      y1: b.y1 + NEAR,
    }))

  // ---------- The plan in cells, cut along everything that counts ----------
  const lines = (i: 0 | 1) => {
    const [lo, hi] = i ? (["y0", "y1"] as const) : (["x0", "x1"] as const)
    const all = [
      near[lo],
      near[hi],
      ...[...old, ...walls, ...kept]
        .filter((b) => !b.poly)
        .flatMap((b) => [b[lo], b[hi]]),
      ...margins.flatMap((b) => [b[lo], b[hi]]),
      ...[...built.rooms, ...rooms].flat().map((p) => p[i]),
      // Where a face may be, just inside a room.
      ...moved.flatMap((s) => {
        const l = lineOf(s)
        return l && l.ax !== i ? [l.c - l.out * NEAR] : []
      }),
      ...[...added, ...gone].flatMap((o) =>
        (o.axis === "x" ? 0 : 1) === i
          ? [o.from - NEAR, o.from, o.from + o.w, o.from + o.w + NEAR]
          : []
      ),
      ...moved.flatMap((s) => {
        if (lineOf(s)) return []
        const [a, b] = [Math.min(s.p[i], s.q[i]), Math.max(s.p[i], s.q[i])]
        const n = Math.ceil((b - a) / 0.1)
        return Array.from({ length: n + 1 }, (_, k) => a + ((b - a) * k) / n)
      }),
    ]
      .filter((v) => v >= near[lo] && v <= near[hi])
      .map((v) => Math.round(v * 1000) / 1000)
      .sort((a, b) => a - b)
    return all.filter((v, k) => !k || v - all[k - 1] > 0.0005)
  }
  const [xs, ys] = [lines(0), lines(1)]
  const skins = moved.flatMap((s) => {
    const l = lineOf(s)
    return l ? [strip({ ...l, out: -l.out }, l.a, l.b, NEAR)] : []
  })
  const state = (polys: Point[][], bands: Band[], x: number, y: number) => {
    const room = polys.some((p) => inside(p, [x, y]))
    if (bands.some((b) => (b.shared || !room) && within(b, x, y))) return "wall"
    return room ? "room" : "out"
  }
  /** The opening of this wall that is there, with what is around it. */
  const openingAt = (list: PlanOpening[], x: number, y: number, around = 0) =>
    list.findIndex((o) => {
      const ax = o.axis === "x" ? 0 : 1
      const along = ax ? y : x
      if (along < o.from - around || along > o.from + o.w + around) return false
      return walls.some(
        (b) =>
          b.ax === ax && Math.abs(b.c - o.at) <= THICKEST && within(b, x, y)
      )
    })

  const bare = level.openings.filter((o) => o.kind === "gap")
  /** The corner of two walls that are not built. */
  const nothing = (x: number, y: number) =>
    !walls.some((b) => b.ax !== null && within(b, x, y)) &&
    bare.some(
      (o) =>
        o.axis === "x" &&
        Math.abs(o.at - y) <= THICKEST &&
        [o.from, o.from + o.w].some(
          (v) =>
            Math.abs(v - x) <= THICKEST &&
            bare.some(
              (k) =>
                k.axis === "y" &&
                Math.abs(k.at - v) < 0.005 &&
                [k.from, k.from + k.w].some((u) => Math.abs(u - o.at) < 0.005)
            )
        )
    )

  const cut = new Cells(xs, ys)
  const drawn = new Cells(xs, ys)
  const floor = new Cells(xs, ys)
  for (let j = 0; j + 1 < ys.length; j++)
    for (let i = 0; i + 1 < xs.length; i++) {
      const [x, y] = [(xs[i] + xs[i + 1]) / 2, (ys[j] + ys[j + 1]) / 2]
      const b = state(built.rooms, old, x, y)
      const a = state(rooms, walls, x, y)
      if (a === "out") {
        if (b !== "out") cut.set(i, j, "all")
        // The outer face of a wall that is no longer there.
        else if (
          margins.some((s) => has(s, x, y)) &&
          !kept.some((k) => within(k, x, y))
        )
          cut.set(i, j, "over")
        continue
      }
      if (a === "room") {
        if (b !== "room") {
          cut.set(i, j, "over")
          floor.set(i, j, "floor")
        } else if (skins.some((s) => has(s, x, y))) cut.set(i, j, "over")
        continue
      }
      const still =
        b === "wall" &&
        kept.some((k) => within(k, x, y)) &&
        openingAt(added, x, y, NEAR) < 0 &&
        openingAt(gone, x, y, NEAR) < 0
      const none = bare.length > 0 && nothing(x, y)
      if (still && !none) continue
      cut.set(i, j, "over")
      if (none) {
        floor.set(i, j, "floor")
        continue
      }
      const n = openingAt(level.openings, x, y)
      drawn.set(i, j, `${n}`)
      floor.set(i, j, "floor")
    }

  const high = level.h
  const boxes: Solid[] = []
  const holes = new Map<number, Box>()
  for (const { box, kind } of drawn.boxes()) {
    const n = Number(kind)
    if (n < 0) {
      boxes.push({ ...box, z0: 0, z1: high })
      continue
    }
    if (level.openings[n].kind === "gap") continue
    const [sill, top] = openingHeights(level.openings[n])
    if (sill > 0.01) boxes.push({ ...box, z0: 0, z1: sill })
    if (high - top > 0.01) boxes.push({ ...box, z0: top, z1: high })
    const all = holes.get(n)
    holes.set(
      n,
      all
        ? {
            x0: Math.min(all.x0, box.x0),
            y0: Math.min(all.y0, box.y0),
            x1: Math.max(all.x1, box.x1),
            y1: Math.max(all.y1, box.y1),
          }
        : box
    )
  }
  const glass: Solid[] = []
  const frame: Solid[] = []
  const leaves: Solid[] = []
  const plugs: Solid[] = []
  for (const [n, hole] of holes) {
    const o = level.openings[n]
    const [z0, top] = openingHeights(o)
    const z1 = Math.min(top, high)
    if (z1 - z0 < 0.1) continue
    plugs.push({ ...hole, z0, z1 })
    const ax = o.axis === "x" ? 0 : 1
    /** A box along the wall, `off` from the middle of its thickness. */
    const put = (
      a: number,
      b: number,
      half: number,
      low: number,
      up: number
    ) => {
      const m = ax ? (hole.x0 + hole.x1) / 2 : (hole.y0 + hole.y1) / 2
      return ax
        ? { x0: m - half, x1: m + half, y0: a, y1: b, z0: low, z1: up }
        : { x0: a, x1: b, y0: m - half, y1: m + half, z0: low, z1: up }
    }
    const [a, b] = ax ? [hole.y0, hole.y1] : [hole.x0, hole.x1]
    if (o.kind === "window") {
      glass.push(put(a, b, 0.01, z0, z1))
      frame.push(
        put(a, a + 0.05, 0.03, z0, z1),
        put(b - 0.05, b, 0.03, z0, z1),
        put(a, b, 0.03, z0, z0 + 0.05),
        put(a, b, 0.03, z1 - 0.05, z1)
      )
      if (b - a > 1.5)
        frame.push(put((a + b) / 2 - 0.025, (a + b) / 2 + 0.025, 0.03, z0, z1))
    } else if (o.kind === "door" && o.slide) {
      const seen = (b - a) * SLID
      const [l0, l1] = o.hinge ? [b - seen, b] : [a, a + seen]
      leaves.push(put(l0, l1, 0.02, 0, z1))
    } else if (o.kind === "door") {
      // Ajar, as the plan draws it.
      const s = o.flip ? 1 : -1
      const from = ax ? (s > 0 ? hole.x1 : hole.x0) : s > 0 ? hole.y1 : hole.y0
      const [c0, c1] = [from, from + s * o.w * 0.9].sort((p, q) => p - q)
      const [l0, l1] = o.hinge ? [b - 0.05, b] : [a, a + 0.05]
      leaves.push(
        ax
          ? { x0: c0, x1: c1, y0: l0, y1: l1, z0: 0, z1: z1 - 0.05 }
          : { x0: l0, x1: l1, y0: c0, y1: c1, z0: 0, z1: z1 - 0.05 }
      )
    }
  }

  const holed = cut.boxes().map(({ box, kind }): Solid => ({
    ...box,
    // A face along the edge goes too.
    x0: box.x0 - 0.002,
    y0: box.y0 - 0.002,
    x1: box.x1 + 0.002,
    y1: box.y1 + 0.002,
    z0: kind === "all" ? -100 : GROUND,
    z1: 100,
  }))
  const wall = colourOf(file, false, "#dfe4f3")
  const list = (boxes: Solid[], color: string, opacity = 1) =>
    boxes.length ? [blocks(boxes, color, opacity)] : []
  return {
    shell: shell
      .map((p) => carved(p, holed))
      .filter((p) => p.position.length > 0),
    walls: [
      ...list(boxes, wall),
      ...ground([...rubbed, ...floor.boxes().map(({ box }) => box)]),
    ],
    fittings: [
      ...list(glass, GLASS, 0.3),
      ...list(frame, FRAME),
      ...list(leaves, LEAF),
    ],
    plugs: list(plugs, wall),
  }
}

/** What each cell of a plan is, then as few boxes as rows and columns allow. */
class Cells {
  private readonly at = new Map<number, string>()
  private readonly xs: number[]
  private readonly ys: number[]
  constructor(xs: number[], ys: number[]) {
    this.xs = xs
    this.ys = ys
  }

  set(i: number, j: number, kind: string) {
    this.at.set(j * this.xs.length + i, kind)
  }

  boxes(): { box: Box; kind: string }[] {
    const { xs, ys, at } = this
    const found: {
      i: number
      k: number
      j: number
      till: number
      kind: string
    }[] = []
    let last = new Map<string, (typeof found)[number]>()
    for (let j = 0; j + 1 < ys.length; j++) {
      const row = new Map<string, (typeof found)[number]>()
      for (let i = 0; i + 1 < xs.length; i++) {
        const kind = at.get(j * xs.length + i)
        if (!kind) continue
        let k = i + 1
        while (k + 1 < xs.length && at.get(j * xs.length + k) === kind) k++
        const name = `${i} ${k} ${kind}`
        const up = last.get(name)
        if (up) up.till = j + 1
        else found.push({ i, k, j, till: j + 1, kind })
        row.set(name, up ?? found.at(-1)!)
        i = k - 1
      }
      last = row
    }
    return found.map(({ i, k, j, till, kind }) => ({
      box: { x0: xs[i], x1: xs[k], y0: ys[j], y1: ys[till] },
      kind,
    }))
  }
}
