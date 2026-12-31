import {
  area,
  edges,
  newId,
  type PlanOpening,
  type Point,
} from "@/lib/home-plan"

// The walls of a file leave a passage up to the ceiling: what it joins is read as one room. A narrow
// one is where a room ends, without a wall.

/** From a narrow door to a wide one. */
const [NARROW, WIDE] = [0.5, 1.25]
/** The two sides of a passage may be this far from each other along it: walls of another thickness. */
const APART = 0.6
/** Less is not a room, in m². */
const LEAST = 1

type Split = { a: Point; b: Point; polys: [Point[], Point[]] }

/** The rooms once closed at their narrow passages, and where. */
export function closedAtPassages(polys: Point[][]): {
  polys: Point[][]
  passages: [Point, Point][]
} {
  const passages: [Point, Point][] = []
  const left = [...polys]
  const rooms: Point[][] = []
  for (let poly = left.shift(); poly; poly = left.shift()) {
    const found = narrowest(poly)
    if (!found) {
      rooms.push(poly)
      continue
    }
    passages.push([found.a, found.b])
    left.unshift(...found.polys)
  }
  return { polys: rooms, passages }
}

/** The openings that say no wall is built there, in the model neither. */
export const gapsOf = (passages: [Point, Point][]): PlanOpening[] =>
  passages.map(([a, b]) => {
    const ax = a[0] === b[0] ? 1 : 0
    const from = Math.min(a[ax], b[ax])
    return {
      id: newId("o"),
      kind: "gap",
      axis: ax ? "y" : "x",
      at: a[1 - ax],
      from,
      w: Math.round((Math.max(a[ax], b[ax]) - from) * 1000) / 1000,
      off: 0,
    }
  })

function narrowest(poly: Point[]): Split | null {
  const way =
    Math.sign(
      edges(poly).reduce((s, [a, b]) => s + a[0] * b[1] - b[0] * a[1], 0)
    ) || 1
  const size = poly.length
  const at = (i: number) => poly[(i + size) % size]
  /** The room is on both sides of this corner: the end of a wall. */
  const turns = poly.map((p, i) => {
    const [a, b] = [at(i - 1), at(i + 1)]
    return (
      way * ((p[0] - a[0]) * (b[1] - p[1]) - (p[1] - a[1]) * (b[0] - p[0])) <
      -1e-6
    )
  })
  let best: (Split & { long: number; least: number }) | null = null
  poly.forEach((p, i) => {
    if (!turns[i]) return
    // The faces of the wall that ends there, carried on.
    for (const from of [at(i - 1), at(i + 1)]) {
      const ax = from[1] === p[1] ? 0 : from[0] === p[0] ? 1 : null
      if (ax === null) continue
      const hit = across(poly, i, ax, Math.sign(p[ax] - from[ax]))
      if (!hit || hit.long < NARROW || hit.long > WIDE) continue
      const { j, q, long } = hit
      const ends = [j, (j + 1) % size].some(
        (k) => turns[k] && Math.abs(poly[k][1 - ax] - p[1 - ax]) <= APART + 1e-6
      )
      if (!ends) continue
      const polys = [
        around(poly, i, j, p, q),
        around(poly, j, i - 1, q, p),
      ] as [Point[], Point[]]
      const least = Math.min(...polys.map(area))
      if (least < LEAST) continue
      // Of the two ends of a passage, the one that leaves the smaller room straight.
      const nearer = best ? long - best.long : -1
      if (nearer < -0.02 || (nearer < 0.02 && least < best!.least))
        best = { a: p, b: q, polys, long, least }
    }
  })
  return best
}

/** What a line from a corner, along an axis, meets first: a side `j` square to it. */
function across(poly: Point[], i: number, ax: 0 | 1, way: number) {
  const p = poly[i]
  let first: { j: number; q: Point; long: number } | null = null
  edges(poly).forEach(([a, b], j) => {
    const c = p[1 - ax]
    const [lo, hi] = [
      Math.min(a[1 - ax], b[1 - ax]),
      Math.max(a[1 - ax], b[1 - ax]),
    ]
    if (hi - lo < 1e-9 || c < lo || c > hi) return
    const v =
      a[ax] + ((b[ax] - a[ax]) * (c - a[1 - ax])) / (b[1 - ax] - a[1 - ax])
    const long = (v - p[ax]) * way
    if (long < 1e-6 || (first && long >= first.long)) return
    first = { j, q: ax ? [c, v] : [v, c], long }
  })
  const met = first as { j: number; q: Point; long: number } | null
  if (!met) return null
  const [a, b] = [poly[met.j], poly[(met.j + 1) % poly.length]]
  return a[ax] === b[ax] ? met : null
}

/** The outline from `start` to `end`, by the corners after `i` up to `j`. */
function around(
  poly: Point[],
  i: number,
  j: number,
  start: Point,
  end: Point
): Point[] {
  const line = [start]
  const size = poly.length
  for (let k = (i + 1) % size; ; k = (k + 1) % size) {
    line.push(poly[k])
    if (k === (j + size) % size) break
  }
  line.push(end)
  return line.filter((p, k) => {
    const q = line.at(k - 1)!
    return p[0] !== q[0] || p[1] !== q[1]
  })
}
