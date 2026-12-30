import { inside, type Box, type Point } from "./home-plan"
import { clipped, eachTriangle, spanOf, type Part } from "./model-import"
import { connected, trianglesOf } from "./model-pieces"

// What a 3D file draws around its home, when one floor is seen by itself: the ground stays, what
// stands on it would hide the rooms.

/** What goes higher than this over the ground floor stands in the garden. */
export const LYING = 0.6
/** The slab of the ground floor is under this. */
const SOLE = 0.03
/** From the rooms to a place under their outside walls. */
const WALL = 0.2
/** The ground in place of a slab goes on under what is around, a hair lower. */
const LAP = 0.1
const SUNK = 0.005
const STEP = 0.5

const full = (parts: Part[]) => parts.filter((p) => p.position.length)

/** The ground with what lies on it, and what stands higher. */
export function splitLand(land: Part[]): { low: Part[]; tall: Part[] } {
  const [low, tall]: Part[][] = [[], []]
  for (const p of land) {
    const [under, over]: number[][] = [[], []]
    for (const piece of connected(p.position)) {
      const high = piece.some((t) =>
        [1, 4, 7].some((k) => p.position[t * 9 + k] > LYING)
      )
      const list = high ? over : under
      for (const t of piece) list.push(t)
    }
    low.push(trianglesOf(p, under))
    tall.push(trianglesOf(p, over))
  }
  return { low: full(low), tall: full(tall) }
}

type Side = { axis: 0 | 2; at: number; way: 1 | -1 }

const sidesOf = (b: Box): Side[] => [
  { axis: 0, at: b.x0, way: -1 },
  { axis: 0, at: b.x1, way: 1 },
  { axis: 2, at: b.y0, way: -1 },
  { axis: 2, at: b.y1, way: 1 },
]

/** How far a point is over a side, to the outside. */
const beyond = (s: Side) => (v: ArrayLike<number>) => (v[s.axis] - s.at) * s.way

const larger = (b: Box, by: number): Box => ({
  x0: b.x0 - by,
  y0: b.y0 - by,
  x1: b.x1 + by,
  y1: b.y1 + by,
})

/** The parts on both sides of a line of the plan; the first is closed where it was cut. */
function cutAt(parts: Part[], s: Side): [Part[], Part[]] {
  const over = beyond(s)
  const kept = full(parts.map((p) => clipped(p, [(v) => -over(v)])))
  const off = full(parts.map((p) => clipped(p, [over])))
  if (!off.length) return [parts, off]
  const foot = spanOf(parts).min.y
  const out = [0, 0, 0]
  out[s.axis] = s.way
  const caps = kept.map((p): Part => {
    const at: number[] = []
    for (let i = 0; i < p.position.length; i += 9) {
      if (p.normal[i + 1] < 0.9) continue
      const corners = [0, 3, 6].map((k) =>
        p.position.subarray(i + k, i + k + 3)
      )
      const edge = corners.filter((v) => Math.abs(over(v)) < 1e-4)
      if (edge.length !== 2) continue
      const [[ax, ay, az], [bx, by, bz]] = edge
      const quad = [
        [ax, ay, az],
        [bx, by, bz],
        [bx, foot, bz],
        [ax, foot, az],
      ]
      // Its front looks to the outside.
      const front = (s.axis ? ax - bx : bz - az) * s.way > 0
      const order = front ? [0, 1, 2, 0, 2, 3] : [0, 2, 1, 0, 3, 2]
      for (const k of order) at.push(...quad[k])
    }
    return {
      ...p,
      map: null,
      uv: null,
      position: new Float32Array(at),
      normal: new Float32Array(at.map((_, i) => out[i % 3])),
    }
  })
  return [[...kept, ...full(caps)], off]
}

/** A good part of it lies under what stands in the garden. */
function covered(slab: Part[], tall: Part[]): boolean {
  const over: Point[][] = []
  eachTriangle(tall, ({ a, b, c, normal }) => {
    if (Math.abs(normal.y) > 0.1)
      over.push([a, b, c].map((v): Point => [v.x, v.z]))
  })
  let [under, all] = [0, 0]
  eachTriangle(slab, ({ a, b, c, normal }) => {
    if (normal.y < 0.9) return
    const poly = [a, b, c].map((v): Point => [v.x, v.z])
    const [xs, ys] = [poly.map((p) => p[0]), poly.map((p) => p[1])]
    const from = (list: number[]) =>
      (Math.floor(Math.min(...list) / STEP) + 0.5) * STEP
    for (let x = from(xs); x < Math.max(...xs); x += STEP)
      for (let y = from(ys); y < Math.max(...ys); y += STEP) {
        if (!inside(poly, [x, y])) continue
        all++
        if (over.some((t) => inside(t, [x, y]))) under++
      }
  })
  return under > all / 3
}

/** What is flat there as the ground goes on: the land often has a hole under a house. */
function patched(slab: Part[], low: Part[]): Part[] {
  let ground: { p: Part; at: number; area: number } | null = null
  for (const p of low) {
    let all = 0
    let best = { at: 0, area: 0 }
    for (let i = 0; i < p.position.length; i += 9) {
      if (Math.abs(p.normal[i + 1]) < 0.9) continue
      const [ax, , az, bx, , bz, cx, , cz] = p.position.subarray(i, i + 9)
      const area = Math.abs((bx - ax) * (cz - az) - (bz - az) * (cx - ax)) / 2
      all += area
      // Its top, not its underside.
      const y = p.position[i + 1]
      const higher = y > p.position[best.at + 1] + 0.01
      if (area > best.area * (higher ? 0.5 : 1)) best = { at: i, area }
    }
    if (all > (ground?.area ?? 0)) ground = { p, at: best.at, area: all }
  }
  if (!ground) return []
  const { p, at } = ground
  const y = p.position[at + 1]
  const [ax, , az, bx, , bz, cx, , cz] = p.position.subarray(at, at + 9)
  const uv = p.uv?.subarray((at / 9) * 6, (at / 9) * 6 + 6)
  const d = (bx - ax) * (cz - az) - (bz - az) * (cx - ax)
  /** Its picture goes on as over that triangle. */
  const seen = (x: number, z: number) => {
    const v = ((x - ax) * (cz - az) - (z - az) * (cx - ax)) / d
    const w = ((bx - ax) * (z - az) - (bz - az) * (x - ax)) / d
    return [0, 1].map(
      (k) => uv![k] + v * (uv![2 + k] - uv![k]) + w * (uv![4 + k] - uv![k])
    )
  }
  const position: number[] = []
  eachTriangle(slab, ({ a, b, c, normal }) => {
    if (normal.y < 0.9) return
    // Towards the four corners, together they go over the edges whatever its shape.
    for (const x of [-LAP, LAP])
      for (const z of [-LAP, LAP])
        for (const v of [a, b, c]) position.push(v.x + x, y - SUNK, v.z + z)
  })
  const corners = Array.from({ length: position.length / 3 }, (_, i) => i * 3)
  return full([
    {
      ...p,
      position: new Float32Array(position),
      normal: new Float32Array(position.map((_, i) => +(i % 3 === 1))),
      uv: uv
        ? new Float32Array(
            corners.flatMap((i) => seen(position[i], position[i + 2]))
          )
        : null,
    },
  ])
}

/**
 * A slab that goes on under the house next door, which only shows with the garden. `own`: the rooms
 * of its floor. `off`: what is out of it; `patch`: the ground in its place.
 */
export function splitSlab(
  shell: Part[],
  own: Box,
  { low, tall }: { low: Part[]; tall: Part[] }
): { shell: Part[]; off: Part[]; patch: Part[] } | null {
  if (!tall.length) return null
  const [slab, rest]: Part[][] = [[], []]
  for (const p of shell) {
    const [flat, other]: number[][] = [[], []]
    for (let t = 0; t * 9 < p.position.length; t++)
      (Math.max(...[1, 4, 7].map((k) => p.position[t * 9 + k])) < SOLE
        ? flat
        : other
      ).push(t)
    slab.push(trianglesOf(p, flat))
    rest.push(trianglesOf(p, other))
  }
  let kept = full(slab)
  const off: Part[] = []
  for (const side of sidesOf(larger(own, WALL))) {
    const [near, far] = cutAt(kept, side)
    if (!far.length || !covered(far, tall)) continue
    kept = near
    off.push(...far)
  }
  if (!off.length) return null
  return { shell: [...full(rest), ...kept], off, patch: patched(off, low) }
}
