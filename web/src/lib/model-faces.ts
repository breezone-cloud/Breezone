import type { Part } from "@/lib/model-import"

// The faces of a 3D file. SketchUp often writes each one twice, once for each side: the volume of
// a wall is then nothing, and neither its outside nor its inside can be told.

type Faces = {
  parts: Part[]
  /** The part of each triangle, and its place in it. */
  from: Uint32Array
  at: Uint32Array
  /** The numbers of its corners. */
  corners: Uint32Array
  points: number[]
}

/** Two corners this near are the same, for something this large. */
const FINE = 1e-5

function facesOf(parts: Part[]): Faces {
  const count = parts.reduce((n, p) => n + p.position.length / 9, 0)
  const from = new Uint32Array(count)
  const at = new Uint32Array(count)
  const corners = new Uint32Array(count * 3)
  const lo = [Infinity, Infinity, Infinity]
  const hi = [-Infinity, -Infinity, -Infinity]
  for (const { position } of parts)
    for (let i = 0; i < position.length; i++) {
      const v = position[i]
      if (v < lo[i % 3]) lo[i % 3] = v
      if (v > hi[i % 3]) hi[i % 3] = v
    }
  const step = Math.max(...hi.map((v, k) => v - lo[k])) * FINE || 1
  const known = new Map<number, number>()
  const points: number[] = []
  let t = 0
  parts.forEach(({ position }, n) => {
    for (let i = 0; i < position.length; i += 9, t++) {
      from[t] = n
      at[t] = i / 9
      for (let c = 0; c < 3; c++) {
        const p = [0, 1, 2].map((k) => position[i + 3 * c + k])
        const [x, y, z] = p.map((v, k) => Math.round((v - lo[k]) / step))
        const key = (x * 131072 + y) * 131072 + z
        let id = known.get(key)
        if (id === undefined) {
          known.set(key, (id = known.size))
          points.push(...p)
        }
        corners[3 * t + c] = id
      }
    }
  })
  return { parts, from, at, corners, points }
}

/** Whether the corners of a triangle go around as those sorted, or the other way. */
const wayOf = (a: number, b: number, c: number) =>
  a < b ? (b < c || c < a ? 1 : -1) : b < c && c < a ? 1 : -1

/** The shells these faces make: those that share an edge with no other, turned the same way. */
function shells({ corners, points }: Faces, faces: number[]) {
  const size = points.length / 3
  /** By edge, the faces along it. */
  const edges = new Map<number, number[]>()
  const edge = (f: number, k: number) => {
    const a = corners[3 * faces[f] + k]
    const b = corners[3 * faces[f] + ((k + 1) % 3)]
    return { key: Math.min(a, b) * size + Math.max(a, b), way: a < b ? 1 : -1 }
  }
  for (let f = 0; f < faces.length; f++)
    for (let k = 0; k < 3; k++) {
      const { key } = edge(f, k)
      const own = edges.get(key)
      if (own) own.push(f)
      else edges.set(key, [f])
    }
  /** 1: as it is; -1: turned over; 0: not seen yet. */
  const turn = new Int8Array(faces.length)
  const found: { faces: number[]; closed: boolean }[] = []
  for (let first = 0; first < faces.length; first++) {
    if (turn[first]) continue
    turn[first] = 1
    const own = [first]
    let twisted = false
    for (let i = 0; i < own.length; i++)
      for (let k = 0; k < 3; k++) {
        const { key, way } = edge(own[i], k)
        const both = edges.get(key)!
        if (both.length !== 2) continue
        const next = both[0] === own[i] ? both[1] : both[0]
        if (next === own[i]) continue
        const back = [0, 1, 2]
          .map((j) => edge(next, j))
          .find((e) => e.key === key)!
        const wanted = back.way === way ? -turn[own[i]] : turn[own[i]]
        if (!turn[next]) {
          turn[next] = wanted
          own.push(next)
        } else if (turn[next] !== wanted) twisted = true
      }
    const sums = new Map<number, number>()
    let volume = 0
    const o = points.slice(3 * corners[3 * faces[first]]).slice(0, 3)
    for (const f of own) {
      for (let k = 0; k < 3; k++) {
        const { key, way } = edge(f, k)
        sums.set(key, (sums.get(key) ?? 0) + way * turn[f])
      }
      const [a, b, c] = [0, 1, 2].map((k) => {
        const p = 3 * corners[3 * faces[f] + k]
        return [points[p] - o[0], points[p + 1] - o[1], points[p + 2] - o[2]]
      })
      volume +=
        turn[f] *
        (a[0] * (b[1] * c[2] - b[2] * c[1]) +
          a[1] * (b[2] * c[0] - b[0] * c[2]) +
          a[2] * (b[0] * c[1] - b[1] * c[0]))
    }
    let open = 0
    for (const n of sums.values()) open += Math.abs(n)
    const closed = !twisted && open <= own.length * 0.15 && volume !== 0
    // Outwards.
    if (closed && volume < 0) for (const f of own) turn[f] = -turn[f] as 1 | -1
    found.push({ faces: own, closed })
  }
  return { turn, found }
}

function pick(p: Part, which: number[], over: boolean[]): Part {
  const list = (from: Float32Array, size: number, back = false) => {
    const out = new Float32Array(which.length * size * 3)
    which.forEach((t, i) => {
      for (let c = 0; c < 3; c++) {
        const at = (3 * t + (over[i] ? 2 - c : c)) * size
        for (let k = 0; k < size; k++)
          out[(3 * i + c) * size + k] =
            from[at + k] * (back && over[i] ? -1 : 1)
      }
    })
    return out
  }
  return {
    ...p,
    position: list(p.position, 3),
    normal: list(p.normal, 3, true),
    uv: p.uv && list(p.uv, 2),
  }
}

/** The parts with these triangles only, some turned over. */
function kept({ parts, from, at }: Faces, own: { t: number; over: boolean }[]) {
  const by = parts.map(() => ({ which: [] as number[], over: [] as boolean[] }))
  for (const { t, over } of own) {
    by[from[t]].which.push(at[t])
    by[from[t]].over.push(over)
  }
  return parts.flatMap((p, n) =>
    by[n].which.length ? [pick(p, by[n].which, by[n].over)] : []
  )
}

/** The volumes apart from the bare surfaces, the faces of the first turned outwards. */
function sorted(all: Faces, faces: { t: number; other?: number }[]) {
  const { turn, found } = shells(
    all,
    faces.map((f) => f.t)
  )
  const parts = [true, false].flatMap((closed) =>
    kept(
      all,
      found
        .filter((s) => s.closed === closed)
        .flatMap((s) => s.faces)
        .map((i) => {
          const { t, other } = faces[i]
          if (turn[i] > 0) return { t, over: false }
          // The side the file gives it there, with its colour.
          if (other !== undefined) return { t: other, over: false }
          return { t, over: closed }
        })
    ).map((p) => ({ ...p, solid: closed }))
  )
  return { parts, closed: found.length > 0 && found.every((s) => s.closed) }
}

/**
 * The faces of an object of a file, each once: of the two written for its sides, the one that looks
 * out of the volume it closes. `closed`: they all close one.
 */
export function oneSided(parts: Part[]): { parts: Part[]; closed: boolean } {
  const all = facesOf(parts)
  const { corners } = all
  const count = all.from.length
  /** By face, its first copy each way. */
  const copies = new Map<string, { front?: number; back?: number }>()
  for (let t = 0; t < count; t++) {
    const own = [corners[3 * t], corners[3 * t + 1], corners[3 * t + 2]]
    const way = wayOf(own[0], own[1], own[2])
    own.sort((a, b) => a - b)
    if (own[0] === own[1] || own[1] === own[2]) continue
    const key = own.join()
    let c = copies.get(key)
    if (!c) copies.set(key, (c = {}))
    if (way > 0) c.front ??= t
    else c.back ??= t
  }
  const faces = [...copies.values()].map(({ front, back }) =>
    front !== undefined && back !== undefined
      ? { t: Math.min(front, back), other: Math.max(front, back) }
      : { t: (front ?? back)! }
  )
  // A few only: where two volumes touch.
  if (faces.filter((f) => "other" in f).length * 2 < faces.length)
    return sorted(
      all,
      Array.from({ length: count }, (_, t) => ({ t }))
    )
  return sorted(all, faces)
}
