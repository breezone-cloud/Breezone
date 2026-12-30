import * as THREE from "three"
import {
  inside,
  middle,
  openingHeights,
  rectangle,
  type PlanLevel,
  type PlanOpening,
  type Point,
} from "@/lib/home-plan"
import {
  clipped,
  gridOver,
  merge,
  shapes,
  spanOf,
  wallsAt,
  type Grid,
  type Part,
  type Span,
} from "@/lib/model-import"
import { connected, trianglesOf } from "@/lib/model-pieces"

// How an imported floor opens to show its inside. Everything is cut at the same height; over it, its
// outside walls stand when they are behind the rooms, and only show through when they are before
// them. The furniture taller than the cut goes down with the walls.

/** Where an imported floor is cut. Not a round height: a window sill just there would flicker. */
export const CUT = 1.347

/** Part of an outside wall: from `a` to `b` along a room, `out` away from it, `deep` to its other side. */
export type Facade = {
  a: Point
  b: Point
  out: Point
  deep: number
  /** In a corner of the home that goes in: standing, it would hide the rooms further on. */
  inner?: boolean
}

/** The outside walls that look the same way: they stand, or not, together. */
export type FacadeTop = {
  out: Point
  /** What is over the cut. */
  parts: Part[]
  /** What closes its openings, when they are hidden. */
  plugs: Part[]
  /** Its outer face, and the line at its top. */
  veil: { face: Part | null; edge: Part | null }
  /** Its windows and its doors over the cut, seen with the veil. */
  fittings: Part[]
}

const CELL = 0.1
/** From a room to the outside, through its wall. */
const THROUGH = 0.9
/** An outside wall is read by pieces this long. */
const STEP = 0.4
/** A piece of furniture against a wall may go past its room, up to the corner. */
const PAST = 0.45
/** An inner corner of the home is cut like a partition when its wall is shorter than this. */
const SHORT = 5
/** What is shorter and slanted, in an outline read on the grid, is no wall. */
const SLANTED = 1
/** Two outside walls that end this near each other make a corner. */
const CORNER = 0.25
/** What the walls close is a room, even out of the plan, when a disc of this radius goes in. */
const ROOMY = 0.45
/** Around the face of a wall towards its room, and to its other side. */
const [INNER, OUTER] = [0.06, 0.6]
/** Room for the outer face of a wall, over what was measured on the grid. */
const MORE = 0.15
/** A face is one of the wall when it is this much of all those that look the same way. */
const LARGE = 0.2
/** The outline of a room goes into its wall by this much at most. */
const SUNK = 0.3

const outerOf = (f: Facade) => Math.max(OUTER, f.deep + MORE)
const pastOf = (f: Facade) => Math.max(PAST, f.deep + MORE)

/** Two rooms along the same wall: what separates them is not wider, nor further back. */
const [GAP, SHIFT] = [1.5, 0.15]
/** Two walls that look the same way, one further out: a partition this thick at most ends between them. */
const PARTITION = 0.6
/** The line at the top of a wall, looked for by pieces this long: what sticks out lower has none. */
const [LINE, PIECE, UNDER] = [0.04, 0.2, 0.25]
/** The two halves of a wall share this much, or the background shows between them. */
const SHARED = 0.01

type Rooms = Pick<PlanLevel["rooms"][number], "poly" | "out">[]

/** The cells one gets to from the edge of the grid. */
function outsideOf(walls: Uint8Array, g: Grid) {
  const seen = new Uint8Array(walls.length)
  const next = [0]
  seen[0] = 1
  while (next.length) {
    const i = next.pop()!
    const x = i % g.w
    for (const [n, fits] of [
      [i - 1, x > 0],
      [i + 1, x < g.w - 1],
      [i - g.w, i >= g.w],
      [i + g.w, i + g.w < walls.length],
    ] as const)
      if (fits && !seen[n] && !walls[n]) {
        seen[n] = 1
        next.push(n)
      }
  }
  return seen
}

/** An opening is closed, whether its file draws a door in it or not. */
function close(walls: Uint8Array, g: Grid, o: PlanOpening) {
  const at = o.at + (o.off ?? 0)
  for (let s = o.from - CELL; s <= o.from + o.w + CELL; s += CELL / 2) {
    const [x, y] = o.axis === "x" ? [s, at] : [at, s]
    const cell = [(x - g.x0) / g.cell, (y - g.y0) / g.cell].map(Math.floor)
    if (cell[0] >= 0 && cell[0] < g.w && cell[1] >= 0 && cell[1] < g.h)
      walls[cell[1] * g.w + cell[0]] = 1
  }
}

/** The outside walls of an imported floor; none when its walls do not close it. */
export function facadesOf(
  shell: Part[],
  { rooms, openings, h }: Pick<PlanLevel, "rooms" | "openings" | "h">
): Facade[] {
  const homely = rooms.filter((r) => !r.out)
  if (!shell.length || !homely.length) return []
  const g = gridOver(spanOf(shell), CELL)
  // Seen at the cut, a balcony with a roof is outside. Over the doors, more is closed.
  for (const y of [CUT, Math.min(2.25, h - 0.15)]) {
    const walls = wallsAt(shell, y, g)
    for (const o of openings) close(walls, g, o)
    const out = outsideOf(walls, g)
    const reached = ([x, y]: Point) => {
      const [i, j] = [
        Math.floor((x - g.x0) / g.cell),
        Math.floor((y - g.y0) / g.cell),
      ]
      return i < 0 || i >= g.w || j < 0 || j >= g.h || !!out[j * g.w + i]
    }
    const open = homely.filter((r) => reached(middle(r.poly))).length
    if (open * 2 < homely.length) {
      // The rooms the plan does not have hold the walls around them too.
      const others = walls.map((v, i) => {
        if (v || out[i]) return 0
        const at: Point = [
          g.x0 + ((i % g.w) + 0.5) * g.cell,
          g.y0 + (Math.floor(i / g.w) + 0.5) * g.cell,
        ]
        return rooms.some((r) => inside(r.poly, at)) ? 0 : 1
      })
      const more = shapes(others, g, Infinity, ROOMY).map((poly) => ({ poly }))
      const found = around([...rooms, ...more], reached, new Set(more))
      return withInner(found, [...homely, ...more])
    }
  }
  return []
}

/** The edges of the rooms with the outside just behind. */
function around(
  rooms: Rooms,
  reached: (p: Point) => boolean,
  rough: Set<Rooms[number]>
): Facade[] {
  const found: Facade[] = []
  const ways = rooms
    .filter((r) => !rough.has(r))
    .flatMap(({ poly }) =>
      poly.map(([x, y], i) => {
        const q = poly[(i + 1) % poly.length]
        const l = Math.hypot(q[0] - x, q[1] - y) || 1
        return [(q[0] - x) / l, (q[1] - y) / l]
      })
    )
  const airy = new Set(rooms.filter((r) => r.out || reached(middle(r.poly))))
  const homely = rooms.filter((r) => !airy.has(r))
  for (const r of rooms)
    r.poly.forEach((p, i) => {
      const q = r.poly[(i + 1) % r.poly.length]
      const l = Math.hypot(q[0] - p[0], q[1] - p[1])
      if (l < 0.05) return
      const mid: Point = [
        (p[0] + q[0]) / 2 + ((q[1] - p[1]) / l) * 0.02,
        (p[1] + q[1]) / 2 - ((q[0] - p[0]) / l) * 0.02,
      ]
      // Its outside is on the right of the way from one to the other.
      const [a, b] = inside(r.poly, mid) ? [q, p] : [p, q]
      const u: Point = [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
      // Read on the grid, an outline has small slanted edges that are not walls.
      const known = ways.some(([x, y]) => {
        const k = Math.abs(x * u[0] + y * u[1])
        return k > 0.99 || k < 0.1
      })
      if (rough.has(r) && l < SLANTED && !known) return
      const out: Point = [u[1], -u[0]]
      const on = (s: number, d = 0): Point => [
        a[0] + u[0] * s + out[0] * d,
        a[1] + u[1] * s + out[1] * d,
      ]
      // Two rooms open to the outside share a partition too.
      const next = !airy.has(r)
        ? homely
        : r.out
          ? rooms
          : rooms.filter((x) => !x.out)
      /** How thick the wall is there; none: a room follows. */
      const thick = (s: number) => {
        let wall = 0
        let past = false
        for (let d = CELL / 2; d <= THROUGH; d += CELL / 2) {
          const at = on(s, d)
          if (next.some((x) => x !== r && inside(x.poly, at))) return null
          past = reached(at)
          // From a balcony, the outside is no news: it has to be behind the wall too.
          if (!airy.has(r)) {
            if (past) return d
          } else if (!past) wall = d
        }
        return past ? wall : null
      }
      const n = Math.max(1, Math.round(l / STEP))
      let from = -1
      let deep = 0
      for (let j = 0; j <= n; j++) {
        const wall = j < n ? thick((l * (j + 0.5)) / n) : null
        if (wall !== null) {
          if (from < 0) from = j
          deep = Math.max(deep, wall)
        } else if (from >= 0) {
          found.push({ a: on((l * from) / n), b: on((l * j) / n), out, deep })
          from = -1
          deep = 0
        }
      }
    })
  return found
}

/** Marks the short walls with rooms further on, on the way they look. */
function withInner(facades: Facade[], rooms: Rooms): Facade[] {
  const ways = byWay(facades)
  return [...ways.values()].flatMap((own) => {
    const { out } = own[0]
    const off = (p: Point) => p[0] * out[0] + p[1] * out[1]
    const most = Math.max(...rooms.flatMap((r) => r.poly.map(off)))
    const short = joined(own).filter(
      ({ a, b }) =>
        most - off(a) > 1 && Math.hypot(b[0] - a[0], b[1] - a[1]) < SHORT
    )
    const along = (p: Point) => p[1] * out[0] - p[0] * out[1]
    return own.map((f) =>
      short.some(
        (s) =>
          Math.abs(off(s.a) - off(f.a)) < SHIFT &&
          along(f.a) >= along(s.a) - 0.01 &&
          along(f.b) <= along(s.b) + 0.01
      )
        ? { ...f, inner: true }
        : f
    )
  })
}

/** Those that look the same way, together. */
function byWay(facades: Facade[]) {
  const ways = new Map<string, Facade[]>()
  for (const f of facades) {
    const key = f.out.map((v) => Math.round(v * 20) + 0).join()
    ways.set(key, [...(ways.get(key) ?? []), f])
  }
  return ways
}

/** How far a facade goes past its end at `end`, towards `way`: through the wall that makes the
 * corner with it. Without one, it stops there: what follows is another wall. */
function cornerOf(end: Point, way: Point, facades: Facade[]) {
  const over = facades
    .filter(
      (f) =>
        f.out[0] * way[0] + f.out[1] * way[1] > 0.7 &&
        [f.a, f.b].some(
          (p) => Math.hypot(p[0] - end[0], p[1] - end[1]) < CORNER
        )
    )
    .map((f) => f.deep + CELL / 2)
  // Short of the face of that other wall.
  return Math.max(-0.002, ...over)
}

/** The planes around the part of a wall behind a facade, and how far a point is behind it. */
function bandOf(f: Facade, high: Part[], facades: Facade[], step = false) {
  const { a, b, out } = f
  const [ux, uy] = [-out[1], out[0]]
  const l = Math.hypot(b[0] - a[0], b[1] - a[1])
  const along = (v: number[]) => (v[0] - a[0]) * ux + (v[2] - a[1]) * uy
  const off = (v: number[]) => (v[0] - a[0]) * out[0] + (v[2] - a[1]) * out[1]
  /** Its faces that look `way`, by 2 cm: their area, and how far the furthest is. */
  const facesOf = (way: 1 | -1) => {
    const faces = new Map<
      number,
      { area: number; far: number; near: number; color: string }
    >()
    for (const p of high)
      for (let i = 0; i < p.position.length; i += 9) {
        const n = p.normal[i] * out[0] + p.normal[i + 2] * out[1]
        if (n * way < 0.7) continue
        const at = [0, 3, 6].map((k) => [
          ...p.position.subarray(i + k, i + k + 3),
        ])
        const deep = off(at[0])
        const s = at.map(along)
        if (deep < -SUNK || deep > outerOf(f)) continue
        if (Math.max(...s) < 0.02 || Math.min(...s) > l - 0.02) continue
        const [q, r] = [1, 2].map((k) => [s[k] - s[0], at[k][1] - at[0][1]])
        const key = Math.round(deep * 50)
        const area = Math.abs(q[0] * r[1] - q[1] * r[0])
        const same = faces.get(key)
        faces.set(key, {
          area: area + (same?.area ?? 0),
          far: Math.max(deep, same?.far ?? -Infinity),
          near: Math.min(deep, same?.near ?? Infinity),
          color: same?.color ?? p.color,
        })
      }
    return [...faces.values()]
  }
  const largeOf = (way: 1 | -1) => {
    const faces = facesOf(way).filter((x) => way < 0 || x.far > 0)
    const all = faces.reduce((n, x) => n + x.area, 0)
    return faces
      .filter((x) => x.area > all * LARGE)
      .sort((p, q) => q.area - p.area)
  }
  // Its face towards the room: the partitions stop there.
  const own = largeOf(-1)
  const inner = step
    ? 0.002
    : own.length
      ? 0.002 - Math.min(...own.map((x) => x.near))
      : INNER
  // Its outer face: what is further, as the roof of a terrace, is not the wall.
  // Between two walls, the furthest face is small.
  const large = step
    ? facesOf(1).filter((x) => x.far > 0 && x.far < f.deep + MORE)
    : largeOf(1)
  const outer = large.length
    ? Math.max(...large.map((x) => x.far)) + 0.002
    : outerOf(f)
  const from = step ? -SHARED : -cornerOf(a, [-ux, -uy], facades)
  const to = l + (step ? SHARED : cornerOf(b, [ux, uy], facades))
  const sides = [
    (v: number[]) => along(v) - from,
    (v: number[]) => to - along(v),
    (v: number[]) => off(v) + inner,
    (v: number[]) => outer - off(v),
  ]
  const at = (s: number, y: number, before: number) => [
    a[0] + ux * s - out[0] * (inner + before),
    y,
    a[1] + uy * s - out[1] * (inner + before),
  ]
  const color = own[0]?.color ?? (step ? high[0]?.color : undefined)
  return { sides, off, along, from, to, long: l, inner, out, at, color }
}

/** The line at the top of a wall, along its outer face. */
function lineOf(own: Part[], { off, along, from, to }: Band): Part[] {
  const tops = facing(own, (n) => n[1] > 0.7)
  if (!tops) return []
  const lines: Part[] = []
  for (let s = from; s < to; s += PIECE) {
    const piece = clipped(tops, [
      (v) => along(v) - s,
      (v) => s + PIECE - along(v),
    ])
    const at: number[][] = []
    for (let i = 0; i < piece.position.length; i += 3)
      at.push([...piece.position.subarray(i, i + 3)])
    if (!at.length) continue
    const low = Math.max(...at.map((v) => v[1])) - UNDER
    const edge = Math.max(...at.filter((v) => v[1] >= low).map(off))
    lines.push(clipped(piece, [(v) => v[1] - low, (v) => off(v) - edge + LINE]))
  }
  return lines
}

type Band = ReturnType<typeof bandOf>

/** What closes a wall where the partitions it holds were cut away: its face has a hole there. */
function patchesOf(high: Part[], band: Band): Part[] {
  const { off, along, from, to, long, inner, out, at, color } = band
  if (!color) return []
  const ROW = 0.05
  // What goes through a plane just before the wall: where along it one gets in and out, by row.
  const rows = new Map<number, [s: number, way: number][]>()
  let top = CUT
  for (const p of high) {
    if (!p.solid) continue
    for (let i = 0; i < p.position.length; i += 9) {
      const v = [0, 3, 6].map((k) => [...p.position.subarray(i + k, i + k + 3)])
      const d = v.map((q) => off(q) + inner + 0.015)
      const ends = v.flatMap((q, k) => {
        const n = (k + 1) % 3
        if (d[k] < 0 === d[n] < 0) return []
        const t = d[k] / (d[k] - d[n])
        return [q.map((x, c) => x + (v[n][c] - x) * t)]
      })
      if (ends.length < 2) continue
      const [[s0, y0], [s1, y1]] = ends
        .map((q) => [along(q), q[1]])
        .sort((p, q) => p[1] - q[1])
      top = Math.max(top, y1)
      const way = p.normal[i] * -out[1] + p.normal[i + 2] * out[0] < 0 ? 1 : -1
      for (let k = Math.ceil((y0 - CUT) / ROW - 0.5); ; k++) {
        const y = CUT + (k + 0.5) * ROW
        if (y >= y1) break
        if (k < 0) continue
        const s = s0 + ((s1 - s0) * (y - y0)) / (y1 - y0)
        rows.set(k, [...(rows.get(k) ?? []), [s, way]])
      }
    }
  }
  const position: number[] = []
  const quad = (a: number, b: number, y0: number, y1: number) => {
    // Over the edges of the hole and just before the wall, or the background shows between them.
    const l = a < 0 ? a : a - SHARED
    const m = b > long ? b : b + SHARED
    const low = y0 - SHARED
    const [p, q, r, s] = [
      [l, low],
      [m, low],
      [m, y1],
      [l, y1],
    ].map(([x, y]) => at(x, y, 0.004))
    position.push(...p, ...q, ...r, ...p, ...r, ...s)
  }
  let open: { a: number; b: number; y: number }[] = []
  const last = Math.max(-1, ...rows.keys())
  for (let k = 0; k <= last + 1; k++) {
    const y = Math.min(top, CUT + k * ROW)
    const now: [number, number][] = []
    let [depth, start] = [0, 0]
    for (const [s, way] of (rows.get(k) ?? []).sort((p, q) => p[0] - q[0])) {
      if (!depth && way > 0) start = s
      depth = Math.max(0, depth + way)
      const [a, b] = [Math.max(from, start), Math.min(to, s)]
      if (!depth && way < 0 && b - a > 0.005) now.push([a, b])
    }
    // Those that go on as they were make one piece.
    const kept = open.filter((o) =>
      now.some(([a, b]) => Math.abs(a - o.a) + Math.abs(b - o.b) < 0.005)
    )
    for (const o of open) if (!kept.includes(o)) quad(o.a, o.b, o.y, y)
    open = [
      ...kept,
      ...now
        .filter(
          ([a, b]) =>
            !kept.some((o) => Math.abs(a - o.a) + Math.abs(b - o.b) < 0.005)
        )
        .map(([a, b]) => ({ a, b, y })),
    ]
  }
  if (!position.length) return []
  const normal = position.map((_, i) => [-out[0], 0, -out[1]][i % 3])
  return [
    {
      color,
      opacity: 1,
      map: null,
      uv: null,
      position: new Float32Array(position),
      normal: new Float32Array(normal),
    },
  ]
}

/** The rooms along the same wall share it. */
function joined(facades: Facade[]): Facade[] {
  const [{ a: o, out }] = facades
  const [ux, uy] = [-out[1], out[0]]
  const along = (p: Point) => (p[0] - o[0]) * ux + (p[1] - o[1]) * uy
  const off = (p: Point) => (p[0] - o[0]) * out[0] + (p[1] - o[1]) * out[1]
  const all: Facade[] = []
  for (const f of [...facades].sort((p, q) => along(p.a) - along(q.a))) {
    const before = all.find(
      (x) =>
        Math.abs(off(x.a) - off(f.a)) < SHIFT && along(f.a) - along(x.b) < GAP
    )
    if (!before) all.push({ ...f })
    else {
      before.deep = Math.max(before.deep, f.deep)
      const by = along(f.b) - along(before.a)
      if (along(f.b) > along(before.b))
        before.b = [before.a[0] + ux * by, before.a[1] + uy * by]
    }
  }
  return all
}

/** What is between two walls that look the same way when the next one is a little further out: the end
 * of a partition, that no room has on its side. */
function stepsOf(walls: Facade[]): Facade[] {
  if (!walls.length) return []
  const { out } = walls[0]
  const along = (p: Point) => p[1] * out[0] - p[0] * out[1]
  const off = (p: Point) => p[0] * out[0] + p[1] * out[1]
  const at = (s: number, d: number): Point => [
    out[0] * d - out[1] * s,
    out[1] * d + out[0] * s,
  ]
  return walls.flatMap((f) =>
    walls.flatMap((next) => {
      const [from, to] = [along(f.b), along(next.a)]
      const [d, e] = [off(f.a), off(next.a)]
      if (to - from < 0.02 || to - from > PARTITION) return []
      if (Math.abs(d - e) < SHIFT || Math.abs(d - e) > THROUGH) return []
      const near = Math.min(d, e)
      const deep = Math.max(d + f.deep, e + next.deep) - near
      return [{ a: at(from, near), b: at(to, near), out, deep }]
    })
  )
}

/** What the outside walls are made of over the cut, by where they look. */
export function facadeTops(
  shell: Part[],
  plugs: Part[],
  facades: Facade[],
  openings: PlanOpening[] = []
): FacadeTop[] {
  const over = (parts: Part[]) =>
    parts
      .map((p) => clipped(p, [(v) => v[1] - CUT + SHARED]))
      .filter((p) => p.position.length)
  const [high, closing] = [over(shell), over(plugs)]
  const fitted = fittingsOf(high, openings)
  const ways = byWay(facades.filter((f) => !f.inner))
  return [...ways.values()].flatMap((own) => {
    const { out } = own[0]
    const walls = joined(own)
    const bands = [
      ...walls.map((f) => bandOf(f, high, facades)),
      ...stepsOf(walls).map((f) => bandOf(f, high, facades, true)),
    ]
    const take = (parts: Part[], k: number) =>
      merge(parts.map((p) => clipped(p, bands[k].sides)))
    const each = bands.map((_, k) => take(high, k))
    if (!each.some((p) => p.length)) return []
    const patches = bands.flatMap((band) => patchesOf(high, band))
    const parts = merge([...each.flat(), ...patches])
    const lines = each.flatMap((own, k) => lineOf(own, bands[k]))
    return [
      {
        out,
        parts,
        plugs: merge(bands.flatMap((_, k) => take(closing, k))),
        veil: {
          face: facing(parts, (n) => n[0] * out[0] + n[2] * out[1] > 0.7),
          edge: merge(lines)[0] ?? null,
        },
        fittings: merge(bands.flatMap((_, k) => take(fitted, k))),
      },
    ]
  })
}

/** How much the frame of a window, a door and the glass show: enough to be told from the veil. */
const [FRAMES, LEAVES, GLASS] = [0.85, 0.5, 0.35]

/** A frame goes over the edges of its hole, and stands this near the line of its wall. */
const [AROUND, THICK] = [0.15, 0.6]
/** The panes of a window are not further apart than this. */
const APART = 0.3

type Hole = Span & { leaf: boolean }

const wider = ({ min, max }: Span, by: number) =>
  new THREE.Box3(min, max).expandByScalar(by)

/** Where the windows and the doors are: those of the plan, and where the file has glass. */
function holesOf(high: Part[], openings: PlanOpening[]): Hole[] {
  const real = openings.filter((o) => o.kind !== "gap")
  const onPlan = real.map((o): Hole => {
    const [lo, hi] = [o.at - THICK, o.at + THICK]
    const [x0, x1, z0, z1] =
      o.axis === "x"
        ? [o.from, o.from + o.w, lo, hi]
        : [lo, hi, o.from, o.from + o.w]
    return {
      min: new THREE.Vector3(x0, 0, z0),
      max: new THREE.Vector3(x1, openingHeights(o)[1], z1),
      leaf: o.kind !== "window",
    }
  })
  let glass: THREE.Box3[] = []
  for (const p of high) {
    if (p.opacity > 0.6) continue
    for (const piece of connected(p.position)) {
      let box = wider(spanOf([trianglesOf(p, piece)]), 0)
      const near = (b: THREE.Box3) => wider(b, APART).intersectsBox(box)
      for (const b of glass.filter(near)) box = box.union(b)
      glass = [...glass.filter((b) => !near(b)), box]
    }
  }
  return [
    ...onPlan,
    ...glass.map(({ min, max }) => ({ min, max, leaf: false })),
  ]
}

/** The glass, and what is as large as an opening at most: its frame or its leaf. */
function fittingsOf(high: Part[], openings: PlanOpening[]): Part[] {
  const holes = holesOf(high, openings).map(({ leaf, ...span }) => ({
    leaf,
    box: wider(span, AROUND),
  }))
  const drawn = (p: Part, opacity: number): Part => ({
    ...p,
    map: null,
    uv: null,
    solid: undefined,
    opacity,
  })
  return high.flatMap((p) => {
    if (p.opacity <= 0.6) return [drawn(p, Math.max(GLASS, p.opacity))]
    const [frames, leaves]: number[][] = [[], []]
    for (const piece of connected(p.position)) {
      const own = wider(spanOf([trianglesOf(p, piece)]), 0)
      const hole = holes.find((h) => h.box.containsBox(own))
      if (!hole) continue
      const list = hole.leaf ? leaves : frames
      for (const t of piece) list.push(t)
    }
    return [
      drawn(trianglesOf(p, frames), FRAMES),
      drawn(trianglesOf(p, leaves), LEAVES),
    ].filter((p) => p.position.length)
  })
}

/** The faces of what one does not see through that look some way. */
function facing(parts: Part[], test: (n: number[]) => boolean): Part | null {
  const at: number[] = []
  const normal: number[] = []
  for (const p of parts) {
    if (p.opacity <= 0.6) continue
    for (let i = 0; i < p.position.length; i += 9) {
      if (!test([...p.normal.subarray(i, i + 3)])) continue
      at.push(...p.position.subarray(i, i + 9))
      normal.push(...p.normal.subarray(i, i + 9))
    }
  }
  if (!at.length) return null
  return {
    color: "",
    opacity: 1,
    map: null,
    uv: null,
    position: new Float32Array(at),
    normal: new Float32Array(normal),
  }
}

/** A piece of furniture is against a wall when it is this near, and not deeper than that. */
const [NEAR, DEEP] = [0.3, 1.1]

/** The outside wall a piece stands against; it covers these points. */
export function against(points: Point[], facades: Facade[]): Point | null {
  let best: { out: Point; deep: number } | null = null
  for (const f of facades) {
    if (f.inner) continue
    const { a, b, out } = f
    const off = points.map(
      (p) => (a[0] - p[0]) * out[0] + (a[1] - p[1]) * out[1]
    )
    const [near, deep] = [Math.min(...off), Math.max(...off)]
    if (near > NEAR || near < -outerOf(f) || deep > DEEP) continue
    const [ux, uy] = [-out[1], out[0]]
    const l = Math.hypot(b[0] - a[0], b[1] - a[1])
    const along = points.map((p) => (p[0] - a[0]) * ux + (p[1] - a[1]) * uy)
    const shared =
      Math.min(l + pastOf(f), Math.max(...along)) -
      Math.max(-pastOf(f), Math.min(...along))
    if (shared <= 0.05) continue
    if (!best || deep < best.deep) best = { out, deep }
  }
  return best && best.out
}

/** What a piece of furniture spans on its floor. */
export type Block = Pick<Span, "min" | "max"> & {
  /** On a balcony or a terrace, nothing goes down. */
  outdoors?: boolean
}

/** How a piece goes down with the wall that looks to `out`, or as soon as its floor is open.
 * `gone`: it was on top of what goes down. */
export type Descent = { out: Point | null; gone: boolean }

/** What starts lower is on the ground. */
const GROUND = 0.3
/** What ends this near the ceiling hangs from it; a mirror on a wall ends lower. */
const HUNG = 0.3

/** The part of the footprint of a piece over another. */
function shareOver(p: Block, on: Block) {
  const [w, d] = (["x", "z"] as const).map((k) => {
    const size = Math.max(p.max[k] - p.min[k], 0.001)
    const both = Math.min(p.max[k], on.max[k]) - Math.max(p.min[k], on.min[k])
    return Math.max(0, both) / size
  })
  return w * d
}

/** What goes down when a floor of this height is open; null: it stays as it is. */
export function descents(
  blocks: Block[],
  facades: Facade[],
  h: number
): (Descent | null)[] {
  const found: (Descent | null)[] = blocks.map(() => null)
  /** What stands on the ground, or on what does. */
  const standing: number[] = []
  const order = blocks
    .map((_, i) => i)
    .sort((i, j) => blocks[i].min.y - blocks[j].min.y)
  for (const i of order) {
    const p = blocks[i]
    const { min, max } = p
    if (p.outdoors || !(max.y >= min.y)) continue
    // On top of another, or on one of its shelves.
    const under = standing.filter(
      (j) => min.y < blocks[j].max.y + 0.05 && shareOver(p, blocks[j]) > 0.5
    )
    const stands = min.y < GROUND || under.length > 0
    if (stands) standing.push(i)
    if (max.y < CUT + 0.02) continue
    const over = min.y > CUT - 0.05
    if (min.y >= GROUND) {
      const carried = under.map((j) => found[j]).find((x) => x)
      if (carried) {
        found[i] = { out: carried.out, gone: over }
        continue
      }
      if (over) continue
    }
    const out = against(rectangle(min.x, min.z, max.x, max.z), facades)
    if (!stands && !out && max.y > h - HUNG) continue
    found[i] = { out, gone: false }
  }
  return found
}

/** What is over the cut comes down on it, in the same order. */
export const lowered = (y: number) => (y > CUT ? CUT + (y - CUT) * 0.004 : y)
