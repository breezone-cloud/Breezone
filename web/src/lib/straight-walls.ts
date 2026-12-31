import { edges, THICKEST, type Point } from "@/lib/home-plan"

/** What one wall may be read apart, from one room to the next. */
const APART = 0.03

type Face = {
  /** The side of an outline, by its room and its first corner. */
  room: number
  i: number
  ax: 0 | 1
  c: number
  a: number
  b: number
  /** On which side of it its room is. */
  way: number
}

/**
 * The rooms found with the faces of one straight wall on one line: read a few centimetres apart from
 * one room to the next, they would be two walls that touch.
 */
export function inLine(polys: Point[][]): Point[][] {
  const faces = polys.flatMap((poly, room) => {
    const sides = edges(poly)
    const round = Math.sign(
      sides.reduce((s, [p, q]) => s + p[0] * q[1] - q[0] * p[1], 0)
    )
    return sides.flatMap(([p, q], i): Face[] => {
      const ax = p[1] === q[1] ? 0 : p[0] === q[0] ? 1 : null
      if (ax === null) return []
      const [a, b] = [Math.min(p[ax], q[ax]), Math.max(p[ax], q[ax])]
      const way = Math.sign(q[ax] - p[ax]) * round
      return [{ room, i, ax, c: p[1 - ax], a, b, way }]
    })
  })
  const lines = polys.map((poly) => poly.map(([x, y]): Point => [x, y]))
  const left = new Set(faces)
  // The longest first: the others come to it.
  for (const f of [...faces].sort((p, q) => q.b - q.a - (p.b - p.a))) {
    if (!left.delete(f)) continue
    const wall = [f]
    for (const g of wall)
      for (const h of left)
        if (
          h.ax === f.ax &&
          h.way === f.way &&
          Math.abs(h.c - f.c) <= APART + 1e-6 &&
          Math.max(h.a, g.a) - Math.min(h.b, g.b) <= THICKEST
        ) {
          left.delete(h)
          wall.push(h)
        }
    for (const { room, i } of wall) {
      const line = lines[room]
      line[i][1 - f.ax] = f.c
      line[(i + 1) % line.length][1 - f.ax] = f.c
    }
  }
  return lines
}
