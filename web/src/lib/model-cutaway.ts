import {
  inside,
  middle,
  rectangle,
  type PlanLevel,
  type PlanOpening,
  type Point,
} from "@/lib/home-plan"
import {
  clipped,
  gridOver,
  merge,
  spanOf,
  wallsAt,
  type Grid,
  type Part,
  type Span,
} from "@/lib/model-import"

// How an imported floor opens to show its inside. Everything is cut at the same height; over it, its
// outside walls stand when they are behind the rooms, and only show through when they are before
// them. The furniture taller than the cut goes down with the walls.

/** Where an imported floor is cut. */
export const CUT = 1.35

/** Part of an outside wall: from `a` to `b` along a room, `out` away from it, `deep` to its other side. */
export type Facade = { a: Point; b: Point; out: Point; deep: number }

/** The outside walls that look the same way: they stand, or not, together. */
export type FacadeTop = {
  out: Point
  /** What is over the cut. */
  parts: Part[]
  /** What closes its openings, when they are hidden. */
  plugs: Part[]
  /** Its outer face, and the line at its top. */
  veil: { face: Part | null; edge: Part | null }
}

const CELL = 0.1
/** From a room to the outside, through its wall. */
const THROUGH = 0.9
/** An outside wall is read by pieces this long. */
const STEP = 0.4
/** The walls go past the rooms, up to the corners. */
const PAST = 0.45
/** Around the face of a wall towards its room, and to its other side. */
const [INNER, OUTER] = [0.06, 0.6]
/** A thicker wall is taken this much further than it was measured. */
const MORE = 0.15
/** The outline of a room goes into its wall by this much at most. */
const SUNK = 0.3

const outerOf = (f: Facade) => Math.max(OUTER, f.deep + MORE)
const pastOf = (f: Facade) => Math.max(PAST, f.deep + MORE)

/** Two rooms along the same wall: what separates them is not wider, nor further back. */
const [GAP, SHIFT] = [1.5, 0.15]
/** The line at the top of a wall, looked for by pieces this long: what sticks out lower has none. */
const [LINE, PIECE, UNDER] = [0.04, 0.2, 0.25]
/** The two halves of a wall share this much, or the background shows between them. */
const SHARED = 0.01

type Rooms = Pick<PlanLevel, "rooms">["rooms"]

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
    if (open * 2 < homely.length) return around(rooms, reached)
  }
  return []
}

/** The edges of the rooms with the outside just behind. */
function around(rooms: Rooms, reached: (p: Point) => boolean): Facade[] {
  const found: Facade[] = []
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

/** The planes around the part of a wall behind a facade, and how far a point is behind it. */
function bandOf(f: Facade, high: Part[]) {
  const { a, b, out } = f
  const [ux, uy] = [-out[1], out[0]]
  const l = Math.hypot(b[0] - a[0], b[1] - a[1])
  const along = (v: number[]) => (v[0] - a[0]) * ux + (v[2] - a[1]) * uy
  const off = (v: number[]) => (v[0] - a[0]) * out[0] + (v[2] - a[1]) * out[1]
  const [past, outer] = [pastOf(f), outerOf(f)]
  // Its face towards the room, when the outline of the room goes into the wall.
  const faces = new Map<number, number>()
  for (const p of high)
    for (let i = 0; i < p.position.length; i += 9) {
      if (p.normal[i] * out[0] + p.normal[i + 2] * out[1] > -0.7) continue
      const at = [0, 3, 6].map((k) => [
        ...p.position.subarray(i + k, i + k + 3),
      ])
      const deep = off(at[0])
      const s = at.map(along)
      if (deep < -SUNK || deep > outer) continue
      if (Math.max(...s) < 0 || Math.min(...s) > l) continue
      const [q, r] = [1, 2].map((k) => [s[k] - s[0], at[k][1] - at[0][1]])
      const key = Math.round(deep * 50)
      const area = Math.abs(q[0] * r[1] - q[1] * r[0])
      faces.set(key, (faces.get(key) ?? 0) + area)
    }
  const [face] = [...faces].sort((p, q) => q[1] - p[1])
  const inner = Math.max(INNER, face ? 0.02 - face[0] / 50 : 0)
  const sides = [
    (v: number[]) => along(v) + past,
    (v: number[]) => l + past - along(v),
    (v: number[]) => off(v) + inner,
    (v: number[]) => outer - off(v),
  ]
  return { sides, off, along, from: -past, to: l + past }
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

/** What the outside walls are made of over the cut, by where they look. */
export function facadeTops(
  shell: Part[],
  plugs: Part[],
  facades: Facade[]
): FacadeTop[] {
  const over = (parts: Part[]) =>
    parts
      .map((p) => clipped(p, [(v) => v[1] - CUT + SHARED]))
      .filter((p) => p.position.length)
  const [high, closing] = [over(shell), over(plugs)]
  const ways = new Map<string, Facade[]>()
  for (const f of facades) {
    const key = f.out.map((v) => Math.round(v * 20) + 0).join()
    ways.set(key, [...(ways.get(key) ?? []), f])
  }
  return [...ways.values()].flatMap((own) => {
    const { out } = own[0]
    const bands = joined(own).map((f) => bandOf(f, high))
    const take = (parts: Part[], k: number) =>
      merge(parts.map((p) => clipped(p, bands[k].sides)))
    const each = bands.map((_, k) => take(high, k))
    const parts = merge(each.flat())
    if (!parts.length) return []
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
      },
    ]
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
/** What ends this near the ceiling hangs from it. */
const HUNG = 0.5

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
