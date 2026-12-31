import * as THREE from "three"
import {
  area,
  boxOf,
  inside,
  round,
  type Box,
  type PlanOpening,
  type Point,
} from "@/lib/home-plan"
import { oneSided } from "@/lib/model-faces"
import { closedAtPassages, gapsOf } from "@/lib/passages"
import { inLine } from "@/lib/straight-walls"
import { piecesOf, type FileObject } from "@/lib/model-pieces"

// What a 3D file says of a home: its groups, its floors, its rooms, and the model of each floor.
// In the model, x goes to the right, y up and z to the front: x and z are the x and y of a plan.

/** The triangles of one material. */
export type Part = {
  color: string
  opacity: number
  map: THREE.Texture | null
  position: Float32Array
  normal: Float32Array
  uv: Float32Array | null
  /** Its faces close volumes, and look out of them; unknown in the models of before. */
  solid?: boolean
}

export type ModelGroup = {
  name: string
  parts: Part[]
  /** What it holds that has a name: its rooms, maybe. */
  named: { name: string; position: Float32Array }[]
  /** What it is made of, read when it is furniture. */
  objects: () => FileObject[]
}

export type Role = "floor" | "roof" | "furniture" | "rooms" | "land" | "ignore"

/** A floor found: the height of its ground and of its ceiling. */
export type Floor = { base: number; top: number; groups: number[] }

export const LAYERS = ["shell", "furniture", "roof", "land"] as const
export type Layer = (typeof LAYERS)[number]
/** What stands on a floor, in its frame. */
export type LevelParts = Record<Layer, Part[]> & { pieces: Piece[] }

/** A piece of furniture of its own: it can be moved. Its parts are around its middle, its heights
 * over the floor; `at` is that middle on the floor. */
export type Piece = {
  name: string
  at: Point
  parts: Part[]
  /** It stands in the garden: a single floor does not show it. */
  land?: boolean
}

/** The furniture a plan can hold on a floor is limited by the server, and some is left for the
 * catalogue: the smallest ones over this stay where they are. */
const MAX_PIECES = 300

/** How a plan names the piece `n` of the model of a floor (`PlanItem.kind`). */
export const pieceKind = (n: number) => `piece-${n}`
export const isPiece = (kind: string) => /^piece-\d+$/.test(kind)

export type LevelFound = {
  h: number
  /** `name` is empty when only the walls told it. */
  rooms: { name: string; poly: Point[] }[]
  /** Where its walls leave a passage between two rooms. */
  gaps: PlanOpening[]
  parts: LevelParts
}

/** What the file draws around the home, in the frame of its floors. */
export const landBox = (found: LevelParts[]): Box | null => {
  const parts = found.flatMap((f) => f.land)
  if (!parts.length) return null
  const { min, max } = spanOf(parts)
  return { x0: min.x, y0: min.z, x1: max.x, y1: max.z }
}

/** How thick a floor is, where the file does not tell. */
const SLAB = 0.2
/** Two floors are further apart. */
const STOREY = 1.8

// ---------- Reading the groups ----------

const isMesh = (o: THREE.Object3D): o is THREE.Mesh =>
  (o as THREE.Mesh).isMesh === true

type Paper = THREE.MeshStandardMaterial | undefined

/** The triangles of an object, by material, where they stand. */
function partsUnder(root: THREE.Object3D): Part[] {
  /** By object of the file: often one mesh for each of its materials. */
  const objects = new Map<THREE.Object3D, Part[]>()
  const whole: Part[] = []
  root.traverse((o) => {
    if (!isMesh(o)) return
    const parts: Part[] = []
    const flat = o.geometry.index ? o.geometry.toNonIndexed() : o.geometry
    const at = flat.getAttribute("position")
    if (!at) return
    if (!flat.getAttribute("normal")) flat.computeVertexNormals()
    const normals = flat.getAttribute("normal")
    const uvs = flat.getAttribute("uv") as THREE.BufferAttribute | undefined
    const turned = new THREE.Matrix3().getNormalMatrix(o.matrixWorld)
    const materials = (
      Array.isArray(o.material) ? o.material : [o.material]
    ) as Paper[]
    const slices =
      materials.length > 1 && flat.groups.length
        ? flat.groups
        : [{ start: 0, count: at.count, materialIndex: 0 }]
    const v = new THREE.Vector3()
    for (const { start, count, materialIndex } of slices) {
      const m = materials[materialIndex ?? 0]
      if (m && (!m.visible || m.opacity < 0.02)) continue
      const n = Math.floor(Math.min(count, at.count - start) / 3) * 3
      if (n <= 0) continue
      const map = m?.map ?? null
      const part: Part = {
        color: `#${(m?.color ?? new THREE.Color("#dfe4f3")).getHexString()}`,
        opacity: m?.transparent ? m.opacity : 1,
        map,
        position: new Float32Array(n * 3),
        normal: new Float32Array(n * 3),
        uv: map && uvs ? new Float32Array(n * 2) : null,
      }
      for (let i = 0; i < n; i++) {
        v.fromBufferAttribute(at, start + i).applyMatrix4(o.matrixWorld)
        v.toArray(part.position, i * 3)
        v.fromBufferAttribute(normals, start + i).applyMatrix3(turned)
        v.normalize().toArray(part.normal, i * 3)
        if (part.uv) {
          part.uv[i * 2] = uvs!.getX(start + i)
          part.uv[i * 2 + 1] = uvs!.getY(start + i)
        }
      }
      if (part.position.every(Number.isFinite)) parts.push(part)
    }
    const own = oneSided(parts)
    const holder = o.parent
    if (own.closed || !holder) whole.push(...own.parts)
    else objects.set(holder, [...(objects.get(holder) ?? []), ...parts])
  })
  return merge([
    ...whole,
    ...[...objects.values()].flatMap((parts) => oneSided(parts).parts),
  ])
}

/** One part for each material. */
export function merge(parts: Part[]): Part[] {
  const by = new Map<string, Part[]>()
  for (const p of parts) {
    if (!p.position.length) continue
    const key = `${p.color} ${p.opacity} ${p.map?.uuid ?? ""} ${!!p.uv} ${!!p.solid}`
    const same = by.get(key)
    if (same) same.push(p)
    else by.set(key, [p])
  }
  const join = (list: Float32Array[]) => {
    const all = new Float32Array(list.reduce((n, a) => n + a.length, 0))
    let at = 0
    for (const a of list) {
      all.set(a, at)
      at += a.length
    }
    return all
  }
  return [...by.values()].map((list) =>
    list.length === 1
      ? list[0]
      : {
          ...list[0],
          position: join(list.map((p) => p.position)),
          normal: join(list.map((p) => p.normal)),
          uv: list[0].uv && join(list.map((p) => p.uv!)),
        }
  )
}

const holds = (o: THREE.Object3D) => {
  let found = false
  o.traverse((x) => (found ||= isMesh(x)))
  return found
}

/** More groups than anyone would sort by hand: the heights tell the floors better. */
const MAX_GROUPS = 40
/** The names the software gives by itself. */
const UNNAMED =
  /^$|^(group|instance|component|mesh|node|object|geom)[_\s-]?\d*$/i

/** The things a group holds: those made of several, or named, are whole. */
function objectsUnder(root: THREE.Object3D): FileObject[] {
  const own = (o: THREE.Object3D): FileObject[] => {
    const kids = o.children.filter(holds)
    return kids.flatMap((c): FileObject[] => {
      const inner = c.children.filter(holds)
      // A folder of furniture rather than one piece.
      const folder =
        (kids.length === 1 && inner.length > 1) ||
        inner.filter((x) => x.children.some(holds)).length > 8
      if (folder && !isMesh(c)) return own(c)
      return [
        {
          name: UNNAMED.test(c.name) ? "" : c.name,
          parts: partsUnder(c),
          whole: inner.length > 1 || !UNNAMED.test(c.name),
        },
      ]
    })
  }
  if (!isMesh(root)) return own(root)
  const alone = root.clone(false)
  alone.matrixWorld.copy(root.matrixWorld)
  return [{ name: "", parts: partsUnder(alone), whole: false }, ...own(root)]
}

/** The groups of a file, as its author sorted them. */
export function groupsOf(root: THREE.Object3D): ModelGroup[] {
  let top = root
  let kids = top.children.filter(holds)
  // A single box around all the others says nothing.
  while (kids.length === 1 && !isMesh(top) && kids[0].children.some(holds)) {
    top = kids[0]
    kids = top.children.filter(holds)
  }
  const whole = () => [
    {
      name: root.name || top.name,
      parts: partsUnder(root),
      named: [],
      objects: () => objectsUnder(root),
    },
  ]
  if (kids.length < 2 || kids.length > MAX_GROUPS) return whole()
  const groups = kids.map((k) => ({
    name: k.name,
    parts: partsUnder(k),
    named: k.children
      .filter((c) => holds(c) && !UNNAMED.test(c.name))
      .map((c) => ({ name: c.name, position: positions(partsUnder(c)) })),
    objects: () => objectsUnder(k),
  }))
  if (isMesh(top)) {
    const own = top.clone(false)
    own.matrixWorld.copy(top.matrixWorld)
    groups.push({
      name: top.name,
      parts: partsUnder(own),
      named: [],
      objects: () => objectsUnder(own),
    })
  }
  return groups.filter((g) => g.parts.length)
}

const positions = (parts: Part[]): Float32Array =>
  merge(
    parts.map((p) => ({ ...p, color: "", opacity: 1, map: null, uv: null }))
  ).at(0)?.position ?? new Float32Array()

// ---------- Its size and its place ----------

export type Span = { min: THREE.Vector3; max: THREE.Vector3 }

export function spanOf(parts: Part[]): Span {
  const min = new THREE.Vector3(Infinity, Infinity, Infinity)
  const max = new THREE.Vector3(-Infinity, -Infinity, -Infinity)
  const v = new THREE.Vector3()
  for (const { position } of parts)
    for (let i = 0; i < position.length; i += 3) {
      v.fromArray(position, i)
      min.min(v)
      max.max(v)
    }
  return { min, max }
}

/** Metres, centimetres, millimetres, inches, feet: the first that makes a home. */
export function guessScale(groups: ModelGroup[]): number {
  const { min, max } = spanOf(groups.flatMap((g) => g.parts))
  const wide = Math.max(max.x - min.x, max.z - min.z)
  const high = max.y - min.y
  return (
    [1, 0.01, 0.001, 0.0254, 0.3048].find(
      (k) => wide * k >= 3 && wide * k <= 80 && high * k <= 40
    ) ?? 1
  )
}

/** How the walls are turned, from the axes of the plan: from -45 to 45 degrees. */
export function wallAngle(groups: ModelGroup[]): number {
  let [x, y] = [0, 0]
  eachTriangle(
    groups.flatMap((g) => g.parts),
    ({ normal: n, area }) => {
      if (Math.abs(n.y) > 0.1) return
      const a = 4 * Math.atan2(n.z, n.x)
      x += area * Math.cos(a)
      y += area * Math.sin(a)
    }
  )
  const deg = (Math.atan2(y, x) * 180) / Math.PI / 4
  return Math.abs(deg) < 0.3 ? 0 : Math.round(deg * 10) / 10
}

type Triangle = {
  a: THREE.Vector3
  b: THREE.Vector3
  c: THREE.Vector3
  normal: THREE.Vector3
  area: number
}

export function eachTriangle(parts: Part[], visit: (t: Triangle) => void) {
  const t = {
    a: new THREE.Vector3(),
    b: new THREE.Vector3(),
    c: new THREE.Vector3(),
    normal: new THREE.Vector3(),
    area: 0,
  }
  const [u, v] = [new THREE.Vector3(), new THREE.Vector3()]
  for (const p of parts)
    for (let i = 0; i < p.position.length; i += 9) {
      t.a.fromArray(p.position, i)
      t.b.fromArray(p.position, i + 3)
      t.c.fromArray(p.position, i + 6)
      u.subVectors(t.b, t.a)
      v.subVectors(t.c, t.a)
      t.normal.crossVectors(u, v)
      const l = t.normal.length()
      if (!l) continue
      t.area = l / 2
      t.normal.divideScalar(l)
      // The side the file gives it.
      if (
        t.normal.x * p.normal[i] +
          t.normal.y * p.normal[i + 1] +
          t.normal.z * p.normal[i + 2] <
        0
      )
        t.normal.negate()
      visit(t)
    }
}

/** The groups in metres, turned by `rot` degrees; `upright`: their height was along z. */
export function settle(
  groups: ModelGroup[],
  { scale, rot, upright }: { scale: number; rot: number; upright: boolean }
): ModelGroup[] {
  const a = (rot * Math.PI) / 180
  const m = new THREE.Matrix4()
    .makeRotationY(-a)
    .scale(new THREE.Vector3(scale, scale, scale))
  if (upright) m.multiply(new THREE.Matrix4().makeRotationX(-Math.PI / 2))
  const turned = new THREE.Matrix3().getNormalMatrix(m)
  const v = new THREE.Vector3()
  const move = (list: Float32Array, how: (v: THREE.Vector3) => void) => {
    const out = new Float32Array(list.length)
    for (let i = 0; i < list.length; i += 3) {
      how(v.fromArray(list, i))
      v.toArray(out, i)
    }
    return out
  }
  const place = (list: Float32Array) => move(list, (p) => p.applyMatrix4(m))
  const settled = (parts: Part[]) =>
    parts.map((p) => ({
      ...p,
      position: place(p.position),
      normal: move(p.normal, (n) => n.applyMatrix3(turned).normalize()),
    }))
  return groups.map((g) => ({
    ...g,
    parts: settled(g.parts),
    objects: () => g.objects().map((o) => ({ ...o, parts: settled(o.parts) })),
    named: g.named.map((n) => ({ ...n, position: place(n.position) })),
  }))
}

// ---------- What each group is ----------

const plain = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()

const WORDS: [Role, RegExp][] = [
  [
    "land",
    /terrain|exterieur|outdoor|outside|jardin|garden|yard|cloture|fence|\bhaies?\b|hedge|veget|arbre|\btrees?\b|arbol|paysag|landscap|piscine|\bpool|piscina|mitoyen|voisin|neighbou?r|vecino|carport|\bsol ext/,
  ],
  ["rooms", /plafond|ceiling|piece|\brooms?\b|habitacion|cielo raso/],
  ["furniture", /mobilier|meuble|furni|mueble|deco/],
  ["roof", /toit|roof|tejado|cubierta|techo/],
  [
    "floor",
    /etage|\brdc\b|\brez\b|sous.?sol|\bcave|comble|grenier|mezzanine|floor|level|niveau|storey|story|basement|attic|planta|\bpiso|sotano|atico/,
  ],
  ["ignore", /personn|people|human|figure|silhouette/],
]

const CEILING = /plafond|ceiling|cielo raso/

/** What each group seems to be, from its name, then from its shape. */
export function guessRoles(groups: ModelGroup[]): Role[] {
  const all = spanOf(groups.flatMap((g) => g.parts))
  const ground = (all.max.x - all.min.x) * (all.max.z - all.min.z)
  const roles = groups.map((g): Role | null => {
    const name = plain(g.name).replace(/_/g, " ")
    const said = WORDS.find(([, words]) => words.test(name))?.[0]
    // Ceilings are never seen, even when nothing names their rooms.
    return said === "rooms" && !g.named.length && !CEILING.test(name)
      ? null
      : (said ?? null)
  })
  // Once the names tell the floors, what they do not name is something else.
  const told = roles.includes("floor")
  return roles.map((role, i) => {
    if (role) return role
    if (told) return "furniture"
    const s = spanOf(groups[i].parts)
    const own = (s.max.x - s.min.x) * (s.max.z - s.min.z)
    return groups.length === 1 ||
      (own > ground * 0.25 && s.max.y - s.min.y > 1.5)
      ? "floor"
      : "furniture"
  })
}

// ---------- The floors ----------

const BIN = 0.05

/** The area lying flat at each height: turned up, or both ways. */
function flats(parts: Part[], up: boolean) {
  const at = new Map<number, number>()
  eachTriangle(parts, ({ a, normal, area }) => {
    if ((up ? normal.y : Math.abs(normal.y)) < 0.95) return
    const bin = Math.round(a.y / BIN)
    at.set(bin, (at.get(bin) ?? 0) + area)
  })
  return [...at].sort(([p], [q]) => p - q)
}

/** The heights that carry a large part of the ground, from the lowest. */
function grounds(parts: Part[], share: number): number[] {
  for (const up of [true, false]) {
    const all = flats(parts, up)
    const most = Math.max(0, ...all.map(([, area]) => area))
    const found = all.filter(([, area]) => area >= most * share && area > 2)
    if (found.length) return found.map(([bin]) => bin * BIN)
  }
  return []
}

/** The floor a name tells, the same for « RDC murs » and « RDC volets »; null: none. */
export function storeyOf(name: string): string | null {
  const s = plain(name).replace(/[_-]+/g, " ")
  if (/\brdc\b|\brez\b|ground floor|planta baja/.test(s)) return "0"
  const n =
    /\br ?\+ ?(\d)\b/.exec(s)?.[1] ??
    /\b(?:etage|floor|level|niveau|storey|story|planta|piso) ?n?(\d)\b/.exec(
      s
    )?.[1] ??
    /\b(\d) ?(?:er|e|eme|st|nd|rd|th|a)? (?:etage|floor|level|storey|story|planta|piso)\b/.exec(
      s
    )?.[1]
  const word =
    /sous.?sol|basement|sotano|\bcave|comble|grenier|attic|atico|mezzanine|etage/.exec(
      s
    )?.[0]
  if (word && word !== "etage") return `${word} ${n ?? ""}`
  return n ?? word ?? null
}

/** Lower than this, it is a part of a floor: its shutters, its doors. */
const LOWEST = 1.5

/** The floors the groups draw: those of the same name, or at about the same height, are one. */
export function floorsByGroup(groups: ModelGroup[], roles: Role[]): Floor[] {
  const by = new Map<string, number[]>()
  groups.forEach((g, i) => {
    if (roles[i] !== "floor") return
    const key = storeyOf(g.name) ?? `group ${i}`
    by.set(key, [...(by.get(key) ?? []), i])
  })
  const found = [...by.values()].map((own) => {
    const parts = own.flatMap((i) => groups[i].parts)
    const { min, max } = spanOf(parts)
    const [first] = grounds(parts, 0.4)
    // A slab high in the group is its ceiling, not its ground.
    const base =
      first !== undefined && first < min.y + (max.y - min.y) * 0.6
        ? first
        : min.y
    return { base, top: max.y, groups: own }
  })
  found.sort((p, q) => p.base - q.base)
  const floors: Floor[] = []
  for (const f of found) {
    const last = floors.at(-1)
    if (last && (f.base - last.base < 1.2 || f.top - f.base < LOWEST)) {
      last.groups.push(...f.groups)
      last.top = Math.max(last.top, f.top)
    } else floors.push(f)
  }
  return closed(floors)
}

/** The floors told by the large flat surfaces that have walls over them. */
export function floorsByHeight(groups: ModelGroup[], roles: Role[]): Floor[] {
  const own = groups.map((_, i) => i).filter((i) => roles[i] === "floor")
  const parts = own.flatMap((i) => groups[i].parts)
  if (!parts.length) return []
  const walls = new Map<number, number>()
  eachTriangle(parts, ({ a, b, c, normal, area }) => {
    if (Math.abs(normal.y) > 0.1) return
    const [lo, hi] = [Math.min(a.y, b.y, c.y), Math.max(a.y, b.y, c.y)]
    const steps = Math.max(1, Math.ceil((hi - lo) / 0.25))
    for (let i = 0; i < steps; i++) {
      const bin = Math.floor((lo + ((i + 0.5) * (hi - lo)) / steps) / 0.25)
      walls.set(bin, (walls.get(bin) ?? 0) + area / steps)
    }
  })
  /** Walls stand over this height, as over a floor and not over a roof. */
  const walled = (y: number) => {
    let sum = 0
    for (let k = 2; k < 6; k++) sum += walls.get(Math.floor(y / 0.25) + k) ?? 0
    return sum > 6
  }
  const floors: Floor[] = []
  const { min, max } = spanOf(parts)
  for (const base of grounds(parts, 0.3)) {
    if (!walled(base) || base - (floors.at(-1)?.base ?? -1e9) < STOREY) continue
    floors.push({ base, top: Math.min(max.y, base + 2.5), groups: own })
  }
  return closed(
    floors.length ? floors : [{ base: min.y, top: max.y, groups: own }]
  )
}

/** Each floor up to the next one, at heights a plan can hold. */
const closed = (floors: Floor[]): Floor[] =>
  floors.map((f, i) => {
    const next = floors[i + 1] as Floor | undefined
    const top = next ? next.base - SLAB : Math.min(f.top, f.base + 8)
    return {
      ...f,
      base: round(f.base),
      top: round(Math.max(top, f.base + 1.5)),
    }
  })

/** The one on the ground: the nearest to the height 0 of the file. */
export const groundOf = (floors: Floor[]) =>
  floors.reduce(
    (best, f, i) => (Math.abs(f.base) < Math.abs(floors[best].base) ? i : best),
    0
  )

// ---------- The model of each floor ----------

type Corner = number[]

/** What is on the right side (0 and over) of all these planes, but the triangles left aside. */
export function clipped(
  p: Part,
  sides: ((v: Corner) => number)[],
  aside: (poly: Corner[]) => boolean = () => false
): Part {
  const out = { position: [], normal: [], uv: [] } as {
    position: number[]
    normal: number[]
    uv: number[]
  }
  const read = (i: number): Corner => [
    ...p.position.subarray(i * 3, i * 3 + 3),
    ...p.normal.subarray(i * 3, i * 3 + 3),
    ...(p.uv?.subarray(i * 2, i * 2 + 2) ?? []),
  ]
  const cut = (poly: Corner[], d: number[]) =>
    poly.flatMap((v, i) => {
      const k = (i + 1) % poly.length
      const [w, a, b] = [poly[k], d[i], d[k]]
      const kept = a >= 0 ? [v] : []
      if (a >= 0 !== b >= 0) {
        const k = a / (a - b)
        kept.push(v.map((x, j) => x + (w[j] - x) * k))
      }
      return kept
    })
  for (let i = 0; i * 3 < p.position.length; i += 3) {
    let poly = [read(i), read(i + 1), read(i + 2)]
    if (aside(poly)) continue
    for (const side of sides) {
      const d = poly.map(side)
      if (d.every((v) => v < 0)) poly = []
      else if (d.some((v) => v < 0)) poly = cut(poly, d)
      if (!poly.length) break
    }
    for (let j = 2; j < poly.length; j++)
      for (const v of [poly[0], poly[j - 1], poly[j]]) {
        out.position.push(v[0], v[1], v[2])
        out.normal.push(v[3], v[4], v[5])
        if (p.uv) out.uv.push(v[6], v[7])
      }
  }
  return {
    ...p,
    position: new Float32Array(out.position),
    normal: new Float32Array(out.normal),
    uv: p.uv && new Float32Array(out.uv),
  }
}

/** What is between two heights. */
export function slice(p: Part, lo: number, hi: number): Part {
  // What lies flat at the top belongs to what is over it.
  const over = (poly: Corner[]) => poly.every((v) => v[1] >= hi)
  return clipped(p, [(v) => v[1] - lo, (v) => hi - v[1]], over)
}

/** The highest floor whose ground is under this height; the lowest one under them all. */
const floorUnder = (floors: Floor[], y: number) =>
  Math.max(
    0,
    floors.findLastIndex((f) => f.base <= y)
  )

/** Whether it is full only matters where it is cut. */
const plainPart = (p: Part): Part => ({ ...p, solid: undefined })

const shifted = (p: Part, by: THREE.Vector3Like): Part => ({
  ...p,
  position: p.position.map(
    (v, i) => v + (i % 3 ? (i % 3 > 1 ? by.z : by.y) : by.x)
  ),
})

type Found = { name: string; parts: Part[]; land?: boolean }
const last = new Map<Role, { groups: ModelGroup[]; found: Found[] }>()

/** The pieces of the groups of a role; the same as before while they do not change. */
function separate(all: ModelGroup[], roles: Role[], role: Role): Found[] {
  const groups = all.filter((_, i) => roles[i] === role)
  let known = last.get(role)
  if (
    known?.groups.length !== groups.length ||
    known.groups.some((g, i) => g !== groups[i])
  ) {
    known = { groups, found: piecesOf(groups.flatMap((g) => g.objects())) }
    last.set(role, known)
  }
  return known.found
}

/** Larger, what is outside is not furniture: a fence, a pool, the house next door. */
const LARGEST = 5

const isLarge = ({ parts }: Found) => {
  const { min, max } = spanOf(parts)
  return Math.max(max.x - min.x, max.z - min.z) > LARGEST
}

/** Each piece around its own middle; `fixed`: those too many to be moved. */
function placed(
  found: Found[],
  by: THREE.Vector3Like
): { pieces: Piece[]; fixed: Part[]; land: Part[] } {
  const sized = found
    .map((p) => {
      const { min, max } = spanOf(p.parts)
      const size = max.clone().sub(min)
      return { p, min, max, size: size.x + size.y + size.z }
    })
    // Those of the garden are the first left aside.
    .sort((a, b) => +!!a.p.land - +!!b.p.land || b.size - a.size)
  const left = (land: boolean) =>
    merge(
      sized
        .slice(MAX_PIECES)
        .filter(({ p }) => !!p.land === land)
        .flatMap(({ p }) => p.parts.map((q) => shifted(plainPart(q), by)))
    )
  return {
    pieces: sized.slice(0, MAX_PIECES).map(({ p, min, max }): Piece => {
      const [x, z] = [(min.x + max.x) / 2, (min.z + max.z) / 2]
      return {
        name: p.name.replace(/[_\s]+/g, " ").trim(),
        at: [round(x + by.x), round(z + by.z)],
        parts: merge(
          p.parts.map((q) => shifted(plainPart(q), { x: -x, y: by.y, z: -z }))
        ),
        ...(p.land && { land: true }),
      }
    }),
    fixed: left(false),
    land: left(true),
  }
}

/** The furniture of a floor imported in one block, piece by piece. */
export function separated(parts: LevelParts): LevelParts {
  const { pieces, fixed } = placed(
    piecesOf([{ name: "", parts: parts.furniture, whole: false }]),
    { x: 0, y: 0, z: 0 }
  )
  return { ...parts, furniture: fixed, pieces: [...parts.pieces, ...pieces] }
}

/**
 * The floors with their model and their rooms, in a frame whose origin is the back left corner of
 * the home. `split`: the floors are cut out of the groups by their heights.
 */
export function levelsOf(
  groups: ModelGroup[],
  roles: Role[],
  floors: Floor[],
  split: boolean
): LevelFound[] {
  if (!floors.length) return []
  const parts: (Record<Layer, Part[]> & { pieces: Found[] })[] = floors.map(
    () => ({
      shell: [],
      furniture: [],
      roof: [],
      land: [],
      pieces: [],
    })
  )
  const outside = parts[groundOf(floors)]
  for (const p of separate(groups, roles, "land"))
    // What has no name there is one of hundreds of plants or stones.
    if (!p.name.trim() || isLarge(p)) outside.land.push(...p.parts)
    else outside.pieces.push({ ...p, land: true })
  for (const p of separate(groups, roles, "furniture")) {
    const { min, max } = spanOf(p.parts)
    // One that goes a little into the floor stands on it.
    const over = min.y + Math.min(0.3, (max.y - min.y) / 2)
    parts[floorUnder(floors, over + 0.05)].pieces.push(p)
  }
  groups.forEach((g, i) => {
    // Each on the floor it covers.
    if (roles[i] === "roof")
      for (const o of g.objects()) {
        const { min, max } = spanOf(o.parts)
        const over = floorUnder(floors, (min.y + max.y) / 2 - 1.5)
        parts[over].roof.push(...o.parts)
      }
    if (roles[i] !== "floor") return
    if (!split)
      return floors.forEach((f, k) => {
        if (f.groups.includes(i)) parts[k].shell.push(...g.parts)
      })
    floors.forEach((f, k) => {
      const next = floors[k + 1] as Floor | undefined
      const from = k ? f.base - SLAB : -Infinity
      const to = next ? next.base - SLAB : f.top
      for (const p of g.parts) {
        parts[k].shell.push(slice(p, from, to))
        // What is over the last ceiling covers the home.
        if (!next) parts[k].roof.push(slice(p, to, Infinity))
      }
    })
  })
  const told = namedRooms(groups, roles, floors)
  const shell = spanOf(parts.flatMap((p) => p.shell))
  const corner = Number.isFinite(shell.min.x)
    ? [shell.min.x, shell.min.z]
    : [0, 0]
  return floors.map((f, k) => {
    const { polys: walls, passages } = closedAtPassages(
      inLine(roomsOfWalls(parts[k].shell, f))
    )
    const total = (list: Point[][]) => list.reduce((n, p) => n + area(p), 0)
    // Those named are the rooms when they make the floor; else they name what the walls close.
    const known = total(told[k].map((r) => r.poly)) > total(walls) * 0.75
    const rooms = known
      ? told[k]
      : named(walls, [...told[k], ...labelsOf(groups, floors, k)])
    const by = { x: -corner[0], y: -f.base, z: -corner[1] }
    const put = (list: Part[]) => merge(list.map((p) => shifted(p, by)))
    const bare = (list: Part[]) => put(list.map(plainPart))
    const local = ([x, y]: Point): Point => [
      round(x - corner[0]),
      round(y - corner[1]),
    ]
    const { pieces, fixed, land } = placed(parts[k].pieces, by)
    return {
      h: Math.min(20, Math.max(1, round(f.top - f.base))),
      rooms: rooms.map((r) => ({
        ...r,
        poly: r.poly.map(local),
      })),
      gaps: known ? [] : gapsOf(passages.map(([a, b]) => [local(a), local(b)])),
      parts: {
        shell: put(parts[k].shell),
        furniture: fixed,
        roof: bare(parts[k].roof),
        land: merge([...bare(parts[k].land), ...land]),
        pieces,
      },
    }
  })
}

/** The model of a floor moved on its plan. */
export const movedParts = (l: LevelParts, x: number, z: number): LevelParts => {
  const go = (list: Part[]) => list.map((p) => shifted(p, { x, y: 0, z }))
  return {
    shell: go(l.shell),
    furniture: go(l.furniture),
    roof: go(l.roof),
    land: go(l.land),
    pieces: l.pieces.map((p) => ({ ...p, at: [p.at[0] + x, p.at[1] + z] })),
  }
}

// ---------- The rooms ----------

/** A grid over a part of the plan; its cells are 0 or 1. */
export type Grid = {
  x0: number
  y0: number
  w: number
  h: number
  cell: number
}

const MAX_CELLS = 4e6

export function gridOver(b: Span, cell: number): Grid {
  const [w, d] = [b.max.x - b.min.x, b.max.z - b.min.z]
  const size = Math.max(cell, Math.sqrt((w * d) / MAX_CELLS))
  return {
    x0: b.min.x - 2 * size,
    y0: b.min.z - 2 * size,
    w: Math.ceil(w / size) + 5,
    h: Math.ceil(d / size) + 5,
    cell: size,
  }
}

/** "Couloir_étage" reads "Couloir": the floor is known. */
export const roomName = (name: string) => {
  const words = name
    .replace(/[_\s]+/g, " ")
    .replace(/^(plafond|sol|ceiling|floor) (?=\S)/i, "")
    .replace(/^\p{Ll}/u, (c) => c.toUpperCase())
    .trim()
  const short = words
    .replace(
      /[\s-]+(rdc|rez-de-chauss[ée]e|[ée]tage|sous-sol|r\+?\d|\d+(st|nd|rd|th) floor|ground floor)$/i,
      ""
    )
    .trim()
  return (short || words).slice(0, 60)
}

/** The rooms the groups name (their ceilings or their grounds), by floor. */
function namedRooms(groups: ModelGroup[], roles: Role[], floors: Floor[]) {
  const rooms: LevelFound["rooms"][] = floors.map(() => [])
  groups.forEach((g, i) => {
    if (roles[i] !== "rooms") return
    for (const { name, position } of g.named) {
      const part = { ...EMPTY, position, normal: new Float32Array(position) }
      const span = spanOf([part])
      const on = floors.findIndex((f) => Math.abs(f.base - span.min.y) < 0.12)
      const k = on >= 0 ? on : floorUnder(floors, span.min.y - 1)
      const grid = gridOver(span, 0.025)
      const [poly] = shapes(filled(position, grid), grid, 1)
      if (poly) rooms[k].push({ name: roomName(name), poly })
    }
  })
  return rooms
}

/** What does not name a room. */
const NOT_ROOM =
  /dalle|slab|chape|plancher|puits|lumiere|skylight|facade|\bmur|cloison|wall|porte|door|fenetre|window|appui|bandeau|loggia/

/** The grounds the groups of a floor name, by room: « Salon », « Chambre ». */
function labelsOf(groups: ModelGroup[], floors: Floor[], k: number) {
  const f = floors[k]
  return f.groups.flatMap((i) =>
    groups[i].named.flatMap(({ name, position }) => {
      const { min, max } = spanOf([{ ...EMPTY, position }])
      const flat = max.y - min.y < 0.1 && Math.abs(max.y - f.base) < 0.15
      if (!flat) return []
      const grid = gridOver({ min, max }, 0.05)
      const [poly] = shapes(filled(position, grid), grid, 1)
      return poly ? [{ name: roomName(name), poly }] : []
    })
  )
}

/** The rooms the walls close, each with the name of the smallest thing that covers most of it. */
function named(
  polys: Point[][],
  labels: { name: string; poly: Point[] }[]
): LevelFound["rooms"] {
  const known = labels
    .filter((l) => !NOT_ROOM.test(plain(l.name)))
    .sort((a, b) => area(a.poly) - area(b.poly))
  const taken = new Map<string, number>()
  return polys.map((poly) => {
    const b = boxOf(poly)!
    const spots: Point[] = []
    for (let i = 0; i < 24; i++)
      for (let j = 0; j < 24; j++) {
        const p: Point = [
          b.x0 + ((i + 0.5) * (b.x1 - b.x0)) / 24,
          b.y0 + ((j + 0.5) * (b.y1 - b.y0)) / 24,
        ]
        if (inside(poly, p)) spots.push(p)
      }
    const own = known.find(
      (l) => spots.filter((p) => inside(l.poly, p)).length > spots.length / 2
    )
    if (!own) return { name: "", poly }
    const n = (taken.get(own.name) ?? 0) + 1
    taken.set(own.name, n)
    return { name: n > 1 ? `${own.name} ${n}` : own.name, poly }
  })
}

const EMPTY: Part = {
  color: "",
  opacity: 1,
  map: null,
  position: new Float32Array(),
  normal: new Float32Array(),
  uv: null,
}

/** The cells the triangles cover, seen from above. */
export function filled(position: Float32Array, g: Grid) {
  const mask = new Uint8Array(g.w * g.h)
  for (let i = 0; i < position.length; i += 9) {
    const [ax, ay, bx, by, cx, cy] = [0, 2, 3, 5, 6, 8].map(
      (k) => (position[i + k] - (k % 3 ? g.y0 : g.x0)) / g.cell
    )
    const area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
    if (Math.abs(area) < 1e-6) continue
    const s = Math.sign(area)
    const x1 = Math.min(g.w - 1, Math.ceil(Math.max(ax, bx, cx)))
    const y1 = Math.min(g.h - 1, Math.ceil(Math.max(ay, by, cy)))
    for (let y = Math.max(0, Math.floor(Math.min(ay, by, cy))); y <= y1; y++)
      for (
        let x = Math.max(0, Math.floor(Math.min(ax, bx, cx)));
        x <= x1;
        x++
      ) {
        const [px, py] = [x + 0.5, y + 0.5]
        if (
          s * ((bx - ax) * (py - ay) - (by - ay) * (px - ax)) >= -1e-6 &&
          s * ((cx - bx) * (py - by) - (cy - by) * (px - bx)) >= -1e-6 &&
          s * ((ax - cx) * (py - cy) - (ay - cy) * (px - cx)) >= -1e-6
        )
          mask[y * g.w + x] = 1
      }
  }
  return mask
}

/** The rooms the walls close, over the doors, or as low as it takes. */
function roomsOfWalls(shell: Part[], f: Floor): Point[][] {
  if (!shell.length) return []
  const span = spanOf(shell)
  const grid = gridOver(span, 0.025)
  let best: Point[][] = []
  for (const h of [2.25, f.top - f.base - 0.15, 1.9, 1.2]) {
    if (h <= 0.3 || f.base + h >= span.max.y) continue
    const rooms = closedBy(shell, f.base + h, grid)
    if (rooms.length > best.length) best = rooms
  }
  if (best.length) return best
  const { min, max } = span
  return [
    [
      [min.x, min.z],
      [max.x, min.z],
      [max.x, max.z],
      [min.x, max.z],
    ],
  ]
}

/** The cells the walls go through at a height. */
export function wallsAt(shell: Part[], y: number, g: Grid): Uint8Array {
  const walls = new Uint8Array(g.w * g.h)
  eachTriangle(shell, ({ a, b, c, normal }) => {
    if (Math.abs(normal.y) > 0.95) return
    const ends: Point[] = []
    for (const [p, q] of [
      [a, b],
      [b, c],
      [c, a],
    ])
      if (p.y < y !== q.y < y) {
        const k = (y - p.y) / (q.y - p.y)
        ends.push([
          (p.x + (q.x - p.x) * k - g.x0) / g.cell,
          (p.z + (q.z - p.z) * k - g.y0) / g.cell,
        ])
      }
    if (ends.length < 2) return
    const [[x0, y0], [x1, y1]] = ends
    const steps = Math.ceil(Math.max(Math.abs(x1 - x0), Math.abs(y1 - y0)) * 2)
    for (let i = 0; i <= steps; i++) {
      const k = steps ? i / steps : 0
      const [cx, cy] = [x0 + (x1 - x0) * k, y0 + (y1 - y0) * k]
      walls[Math.floor(cy) * g.w + Math.floor(cx)] = 1
    }
  })
  return walls
}

function closedBy(shell: Part[], y: number, g: Grid): Point[][] {
  const free = wallsAt(shell, y, g).map((v) => 1 - v)
  return shapes(free, g, Infinity, 0.35)
}

/**
 * The outlines of what holds together in a mask, the largest first. `wide`: only what is not on the
 * edge of the grid, and lets a disc of this radius in: neither the outside nor the inside of a wall.
 */
export function shapes(
  mask: Uint8Array,
  g: Grid,
  most: number,
  wide = 0
): Point[][] {
  const seen = new Int32Array(mask.length)
  const far = wide ? distances(mask, g) : null
  const found: { cells: number; id: number }[] = []
  let id = 0
  for (let i = 0; i < mask.length; i++) {
    if (!mask[i] || seen[i]) continue
    seen[i] = ++id
    const todo = [i]
    let [cells, edge, room] = [0, false, 0]
    while (todo.length) {
      const c = todo.pop()!
      const x = c % g.w
      cells++
      if (far) room = Math.max(room, far[c])
      if (x === 0 || x === g.w - 1 || c < g.w || c >= mask.length - g.w)
        edge = true
      for (const n of [c - 1, c + 1, c - g.w, c + g.w])
        if (
          mask[n] &&
          !seen[n] &&
          (Math.abs(n - c) > 1 || n % g.w !== 0 || n < c)
        ) {
          seen[n] = id
          todo.push(n)
        }
    }
    const area = cells * g.cell ** 2
    if (wide ? !edge && area > 0.9 && room * g.cell >= wide : area > 0.3)
      found.push({ cells, id })
  }
  return found
    .sort((a, b) => b.cells - a.cells)
    .slice(0, Math.min(most, 60))
    .flatMap(({ id }) => {
      const line = outline((x, y) => seen[y * g.w + x] === id, seen, id, g)
      let poly = line
      for (let far = 1.3; poly.length > 3 && far < 12; far *= 1.5) {
        poly = simpler(line, far)
        if (poly.length <= 60) break
      }
      return poly.length >= 3 && poly.length <= 60
        ? [
            straight(
              poly.map(([x, y]): Point => [
                g.x0 + x * g.cell,
                g.y0 + y * g.cell,
              ])
            ),
          ]
        : []
    })
}

/** The sides a few centimetres askew go along the walls. */
function straight(poly: Point[]): Point[] {
  const line = poly.map(([x, y]): Point => [x, y])
  line.forEach((p, i) => {
    const q = line[(i + 1) % line.length]
    for (const [k, l] of [
      [0, 1],
      [1, 0],
    ]) {
      const off = Math.abs(p[k] - q[k])
      if (off < 0.1 && Math.abs(p[l] - q[l]) > 8 * off)
        p[k] = q[k] = (p[k] + q[k]) / 2
    }
  })
  return line
}

/** How many cells each one is from the nearest wall. */
function distances(mask: Uint8Array, g: Grid) {
  const far = new Float32Array(mask.length)
  const near = (i: number, by: number[]) => {
    if (!mask[i]) return
    let d = 1e9
    for (const n of by) d = Math.min(d, (far[n] ?? 0) + 1)
    far[i] = far[i] ? Math.min(far[i], d) : d
  }
  for (let i = 0; i < mask.length; i++)
    near(i, [i - 1, i - g.w, i - g.w - 1, i - g.w + 1])
  for (let i = mask.length - 1; i >= 0; i--)
    near(i, [i + 1, i + g.w, i + g.w + 1, i + g.w - 1])
  return far
}

/** The longest line around the cells of a shape. */
function outline(
  own: (x: number, y: number) => boolean,
  seen: Int32Array,
  id: number,
  g: Grid
): Point[] {
  const next = new Map<number, number[]>()
  const w = g.w + 1
  const add = (x0: number, y0: number, x1: number, y1: number) => {
    const from = y0 * w + x0
    const to = y1 * w + x1
    const known = next.get(from)
    if (known) known.push(to)
    else next.set(from, [to])
  }
  for (let i = 0; i < seen.length; i++) {
    if (seen[i] !== id) continue
    const [x, y] = [i % g.w, Math.floor(i / g.w)]
    if (y === 0 || !own(x, y - 1)) add(x, y, x + 1, y)
    if (x === g.w - 1 || !own(x + 1, y)) add(x + 1, y, x + 1, y + 1)
    if (y === g.h - 1 || !own(x, y + 1)) add(x + 1, y + 1, x, y + 1)
    if (x === 0 || !own(x - 1, y)) add(x, y + 1, x, y)
  }
  let best: number[] = []
  for (const start of next.keys()) {
    const line: number[] = []
    let at = start
    for (let to = next.get(at)?.pop(); to !== undefined;) {
      line.push(at)
      at = to
      if (at === start) break
      to = next.get(at)?.pop()
    }
    if (line.length > best.length) best = line
  }
  return best.map((p): Point => [p % w, Math.floor(p / w)])
}

/** The line without the points nearer than `far` to the straight line between those kept. */
function simpler(line: Point[], far: number): Point[] {
  if (line.length < 4) return line
  // From a corner of the box around it: always a corner of the shape.
  let first = 0
  line.forEach(([x, y], i) => {
    const [bx, by] = line[first]
    if (x + y < bx + by) first = i
  })
  const ring = [...line.slice(first), ...line.slice(0, first)]
  let opposite = 0
  ring.forEach(([x, y], i) => {
    const d = (p: Point) => Math.hypot(p[0] - ring[0][0], p[1] - ring[0][1])
    if (d([x, y]) > d(ring[opposite])) opposite = i
  })
  const thin = (list: Point[]): Point[] => {
    const [a, b] = [list[0], list.at(-1)!]
    const l = Math.hypot(b[0] - a[0], b[1] - a[1]) || 1
    let [at, most] = [0, 0]
    list.forEach((p, i) => {
      const d =
        Math.abs(
          (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
        ) / l
      if (d > most) [at, most] = [i, d]
    })
    return most > far
      ? [...thin(list.slice(0, at + 1)).slice(0, -1), ...thin(list.slice(at))]
      : [a, b]
  }
  return [
    ...thin(ring.slice(0, opposite + 1)).slice(0, -1),
    ...thin([...ring.slice(opposite), ring[0]]).slice(0, -1),
  ]
}
