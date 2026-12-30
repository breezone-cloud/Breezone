import type { Part } from "@/lib/model-import"

// Tells the pieces of furniture of a 3D file from each other. A file often draws a table as five
// boxes among all the others: what touches is one piece.

/** Something the file holds. `whole`: its author made it one thing. */
export type FileObject = { name: string; parts: Part[]; whole: boolean }

/** Two surfaces this close touch, in metres. */
const TOUCH = 0.01
const STEP = 0.02
const VOXEL = 0.025
/** The points of a surface that are the same corner. */
const CORNER = 1000

type Span = [number, number, number, number, number, number]

const key = (x: number, y: number, z: number) =>
  // 17 bits each: 65 m around the middle, to the millimetre.
  (x + 65536) * 2 ** 34 + (y + 65536) * 2 ** 17 + (z + 65536)

class Sets {
  private up: number[]
  constructor(n: number) {
    this.up = Array.from({ length: n }, (_, i) => i)
  }
  find(i: number): number {
    while (this.up[i] !== i) i = this.up[i] = this.up[this.up[i]]
    return i
  }
  join(a: number, b: number) {
    this.up[this.find(a)] = this.find(b)
  }
}

/** Some of the triangles of a part. */
export const trianglesOf = (p: Part, which: number[]): Part => ({
  ...p,
  position: pick(p.position, 9, which),
  normal: pick(p.normal, 9, which),
  uv: p.uv && pick(p.uv, 6, which),
})

/** The triangles that share corners, as lists of numbers of triangles. */
export function connected(at: Float32Array): number[][] {
  const count = at.length / 9
  const sets = new Sets(count)
  const corners = new Map<number, number>()
  for (let i = 0; i < at.length; i += 3) {
    const k = key(
      Math.round(at[i] * CORNER),
      Math.round(at[i + 1] * CORNER),
      Math.round(at[i + 2] * CORNER)
    )
    const t = Math.floor(i / 9)
    const known = corners.get(k)
    if (known === undefined) corners.set(k, t)
    else sets.join(t, known)
  }
  return groups(sets, count)
}

function groups(sets: Sets, count: number): number[][] {
  const by = new Map<number, number[]>()
  for (let i = 0; i < count; i++) {
    const s = sets.find(i)
    const list = by.get(s)
    if (list) list.push(i)
    else by.set(s, [i])
  }
  return [...by.values()]
}

function spanOf(at: Float32Array, triangles: number[]): Span {
  const s: Span = [
    Infinity,
    Infinity,
    Infinity,
    -Infinity,
    -Infinity,
    -Infinity,
  ]
  for (const t of triangles)
    for (let i = t * 9; i < t * 9 + 9; i++) {
      const axis = i % 3
      if (at[i] < s[axis]) s[axis] = at[i]
      if (at[i] > s[axis + 3]) s[axis + 3] = at[i]
    }
  return s
}

const near = (a: Span, b: Span) =>
  [0, 1, 2].every(
    (k) => a[k] <= b[k + 3] + 2 * TOUCH && b[k] <= a[k + 3] + 2 * TOUCH
  )

/** Large and flat, with nothing of what it touches under it: a rug lies under the others and does
 * not hold them. A table top has its legs. */
const isRug = (s: Span, around: Span[]) =>
  s[4] - s[1] < 0.04 &&
  (s[3] - s[0]) * (s[5] - s[2]) > 1.5 &&
  around.every((o) => o[1] > s[1] - 0.02)

/** A cable, a rod, that ends on the middle of what hangs there. */
const holdsUp = (rod: Span, o: Span) => {
  const [x, z] = [(rod[0] + rod[3]) / 2, (rod[2] + rod[5]) / 2]
  return (
    rod[3] - rod[0] < 0.15 &&
    rod[5] - rod[2] < 0.15 &&
    Math.abs(rod[1] - o[4]) < 0.03 &&
    Math.abs(x - (o[0] + o[3]) / 2) < 0.05 &&
    Math.abs(z - (o[2] + o[5]) / 2) < 0.05
  )
}

/** The shapes that touch, together. */
function touching(at: Float32Array, shapes: number[][]) {
  const sets = new Sets(shapes.length)
  const spans = shapes.map((s) => spanOf(at, s))
  const order = spans.map((_, i) => i).sort((a, b) => spans[a][0] - spans[b][0])
  const around = shapes.map((): Span[] => [])
  order.forEach((a, n) => {
    for (let m = n + 1; m < order.length; m++) {
      const b = order[m]
      if (spans[b][0] > spans[a][3] + 2 * TOUCH) break
      if (!near(spans[a], spans[b])) continue
      around[a].push(spans[b])
      around[b].push(spans[a])
      if (holdsUp(spans[a], spans[b]) || holdsUp(spans[b], spans[a]))
        sets.join(a, b)
    }
  })
  const rugs = spans.map((s, i) => isRug(s, around[i]))
  const owner = new Map<number, number>()
  const cell = (v: number) => Math.floor(v / VOXEL)
  const visit = (i: number, x: number, y: number, z: number) => {
    for (const dx of [-TOUCH, TOUCH])
      for (const dy of [-TOUCH, TOUCH])
        for (const dz of [-TOUCH, TOUCH]) {
          const known = owner.get(key(cell(x + dx), cell(y + dy), cell(z + dz)))
          if (known !== undefined) sets.join(i, known)
        }
    const own = key(cell(x), cell(y), cell(z))
    if (!owner.has(own)) owner.set(own, i)
  }
  for (const i of order) {
    // Only where another one may touch it.
    if (!around[i].length || rugs[i]) continue
    for (const t of shapes[i]) {
      const p = at.subarray(t * 9, t * 9 + 9)
      const long = Math.max(
        Math.hypot(p[3] - p[0], p[4] - p[1], p[5] - p[2]),
        Math.hypot(p[6] - p[0], p[7] - p[1], p[8] - p[2]),
        Math.hypot(p[6] - p[3], p[7] - p[4], p[8] - p[5])
      )
      const n = Math.min(400, Math.max(1, Math.ceil(long / STEP)))
      for (let a = 0; a <= n; a++)
        for (let b = 0; a + b <= n; b++) {
          const on = (k: number) =>
            p[k] + ((p[k + 3] - p[k]) * a) / n + ((p[k + 6] - p[k]) * b) / n
          const [x, y, z] = [on(0), on(1), on(2)]
          if (hasNear(around[i], x, y, z)) visit(i, x, y, z)
        }
    }
  }
  return groups(sets, shapes.length).map((g) => g.flatMap((i) => shapes[i]))
}

const hasNear = (spans: Span[], x: number, y: number, z: number) =>
  spans.some(
    (s) =>
      x >= s[0] - 2 * TOUCH &&
      x <= s[3] + 2 * TOUCH &&
      y >= s[1] - 2 * TOUCH &&
      y <= s[4] + 2 * TOUCH &&
      z >= s[2] - 2 * TOUCH &&
      z <= s[5] + 2 * TOUCH
  )

const pick = (list: Float32Array, size: number, which: number[]) => {
  const out = new Float32Array(which.length * size)
  which.forEach((t, k) =>
    out.set(list.subarray(t * size, (t + 1) * size), k * size)
  )
  return out
}

const whole = (parts: Part[]): Span =>
  parts
    .map((p) =>
      spanOf(
        p.position,
        Array.from({ length: p.position.length / 9 }, (_, i) => i)
      )
    )
    .reduce((a, b) => [
      Math.min(a[0], b[0]),
      Math.min(a[1], b[1]),
      Math.min(a[2], b[2]),
      Math.max(a[3], b[3]),
      Math.max(a[4], b[4]),
      Math.max(a[5], b[5]),
    ])

/** Too large to be one piece: the furniture of a room, put together. */
function isRoomful(parts: Part[]) {
  const s = whole(parts)
  const [w, d] = [s[3] - s[0], s[5] - s[2]]
  return Math.max(w, d) > 4.5 && Math.min(w, d) > 2.5
}

/**
 * The pieces of furniture of these objects, in metres: those their author made, and what touches
 * among the others.
 */
export function piecesOf(
  objects: FileObject[]
): { name: string; parts: Part[] }[] {
  const made = objects.filter((o) => o.whole && !isRoomful(o.parts))
  const parts = objects.filter((o) => !made.includes(o)).flatMap((o) => o.parts)
  const all = new Float32Array(parts.reduce((n, p) => n + p.position.length, 0))
  /** The first triangle of each part. */
  const starts: number[] = []
  let at = 0
  for (const p of parts) {
    starts.push(at / 9)
    all.set(p.position, at)
    at += p.position.length
  }
  const loose = touching(all, connected(all)).map((triangles) => {
    const own = new Map<number, number[]>()
    for (const t of triangles) {
      const part = starts.findLastIndex((s) => s <= t)
      const list = own.get(part)
      if (list) list.push(t - starts[part])
      else own.set(part, [t - starts[part]])
    }
    return {
      name: "",
      parts: [...own].map(([k, which]) => {
        const p = parts[k]
        return {
          ...p,
          position: pick(p.position, 9, which),
          normal: pick(p.normal, 9, which),
          uv: p.uv && pick(p.uv, 6, which),
        }
      }),
    }
  })
  const found = made.map(({ name, parts }) => ({ name, parts: [...parts] }))
  const spans = found.map((p) => whole(p.parts))
  for (const p of loose) {
    const rod = whole(p.parts)
    const lamp = spans.findIndex((s) => holdsUp(rod, s))
    if (lamp < 0) found.push(p)
    else found[lamp].parts.push(...p.parts)
  }
  return found
}
