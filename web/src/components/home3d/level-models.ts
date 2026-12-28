import { useEffect, useState } from "react"
import * as THREE from "three"
import { api, homeModel } from "@/lib/api"
import {
  inside,
  newId,
  type HomePlan,
  type PlanItem,
  type PlanLevel,
  type PlanRoom,
  type Point,
} from "@/lib/home-plan"
import {
  LAYERS,
  isPiece,
  pieceKind,
  separated,
  type Layer,
  type LevelParts,
  type Part,
} from "@/lib/model-import"
import { windowsOf } from "@/lib/model-openings"
import { reshaped } from "@/lib/model-walls"
import { fromKit, kitReady, loadKit } from "./kit"

/** What a floor imported from a 3D file shows, by material. */
export type ModelPiece = {
  layer: Layer | "piece"
  /** The piece of furniture it is a part of, around its own middle: its kind and its name. */
  piece?: { kind: string; name: string }
  color: string
  opacity: number
  map: THREE.Texture | null
  geometry: THREE.BufferGeometry
  /** Its faces close it: once cut, it is seen full. */
  solid: boolean
  /** It closes an opening of a wall drawn again, when they are hidden. */
  plug?: boolean
}

/** The models read, kept for the next page; null: gone from the server. */
const known = new Map<string, ModelPiece[] | null>()
const reading = new Map<string, Promise<void>>()

/** What a floor shows; none: its walls are drawn from its rooms. */
export const modelOf = (id: string | undefined) => (id && known.get(id)) || null

/** The server no longer has it. */
export const modelGone = (id: string | undefined) =>
  !!id && known.get(id) === null

/** A model not sent yet, to see it on the plan. */
export function showModel(id: string, parts: LevelParts) {
  known.set(id, pieces(parts))
}

const SHOWN = "shown-"
let count = 0
export const shownId = () => `${SHOWN}${count++}`

/** Frees the models shown, but those still on the plan. */
export function keepShown(ids: string[]) {
  for (const [id, model] of known)
    if (id.startsWith(SHOWN) && !ids.includes(id)) {
      for (const p of model ?? []) p.geometry.dispose()
      known.delete(id)
    }
}

/** The model shown under this name goes on under the one the server gave. */
export function renameModel(from: string, to: string) {
  const model = known.get(from)
  known.delete(from)
  if (model) known.set(to, model)
}

/** The last floors whose walls were changed. */
const changed = new Map<string, { key: string; pieces: ModelPiece[] }>()

/** What a floor shows with the walls of its plan. */
export function modelFor(level: PlanLevel): ModelPiece[] | null {
  const model = modelOf(level.model)
  if (!model || !level.built) return model
  const { built, h, openings, rooms } = level
  const key = JSON.stringify([
    level.model,
    h,
    built,
    openings,
    rooms.map((r) => [r.out, r.poly]),
  ])
  const last = changed.get(level.id)
  if (last?.key === key) return last.pieces
  const own = model.filter((p) => p.layer === "shell")
  const made = reshaped(own.map(partOf), level)
  if (!made) return model
  const solids = new Set(own.filter((p) => p.solid).map((p) => p.color))
  const piece = (p: Part, solid: boolean, plug = false): ModelPiece => ({
    layer: "shell",
    color: p.color,
    opacity: p.opacity,
    map: p.map,
    geometry: geometryOf(p),
    solid,
    ...(plug && { plug }),
  })
  const pieces = [
    ...model.filter((p) => p.layer !== "shell"),
    ...made.shell.map((p) => piece(p, solids.has(p.color))),
    ...made.walls.map((p) => piece(p, true)),
    ...made.fittings.map((p) => piece(p, p.opacity === 1)),
    ...made.plugs.map((p) => piece(p, true, true)),
  ]
  changed.set(level.id, { key, pieces })
  return pieces
}

function pieces(parts: LevelParts): ModelPiece[] {
  const piece = (layer: ModelPiece["layer"], p: Part): ModelPiece => {
    const geometry = geometryOf(p)
    return {
      layer,
      color: p.color,
      opacity: p.opacity,
      map: p.map,
      geometry,
      solid: layer === "shell" && closed(geometry),
    }
  }
  return [
    ...LAYERS.flatMap((layer) => parts[layer].map((p) => piece(layer, p))),
    ...parts.pieces.flatMap(({ name, parts }, n) =>
      parts.map((p) => ({
        ...piece("piece", p),
        piece: { kind: pieceKind(n), name },
      }))
    ),
  ]
}

/** The furniture a floor starts with: what its file holds, where it is there. */
export const itemsOf = (parts: LevelParts): PlanItem[] =>
  parts.pieces.map(({ at: [x, y] }, n) => ({
    id: newId("i"),
    kind: pieceKind(n),
    x,
    y,
    rot: 0,
  }))

/** Its furniture was imported in one block. */
export function inOneBlock(id: string | undefined) {
  const model = modelOf(id)
  return (
    !!model?.some((p) => p.layer === "furniture") &&
    !model.some((p) => p.layer === "piece")
  )
}

/** The model of a floor with its furniture piece by piece, sent to the server. */
export async function separateFurniture(id: string) {
  const of = (layer: Layer) =>
    (modelOf(id) ?? []).filter((p) => p.layer === layer).map(partOf)
  const parts = separated({
    shell: of("shell"),
    furniture: of("furniture"),
    roof: of("roof"),
    pieces: [],
  })
  const { id: model } = await api.sendHomeModel(await fileOf(parts))
  showModel(model, parts)
  return { model, items: itemsOf(parts) }
}

/** The windows of an imported floor. */
export const windowsIn = (id: string, rooms: PlanRoom[]) =>
  windowsOf(
    (modelOf(id) ?? []).filter((p) => p.layer === "shell").map(partOf),
    rooms
  )

function partOf({ color, opacity, map, geometry }: ModelPiece): Part {
  const g = geometry.index ? geometry.toNonIndexed() : geometry
  const read = (name: string) => {
    const a = g.getAttribute(name) as THREE.BufferAttribute | undefined
    if (!a) return null
    const out = new Float32Array(a.count * a.itemSize)
    for (let i = 0; i < a.count; i++)
      for (let k = 0; k < a.itemSize; k++)
        out[i * a.itemSize + k] = a.getComponent(i, k)
    return out
  }
  return {
    color,
    opacity,
    map,
    position: read("position")!,
    normal: read("normal")!,
    uv: read("uv"),
  }
}

function geometryOf(p: Part) {
  const g = new THREE.BufferGeometry()
  g.setAttribute("position", new THREE.BufferAttribute(p.position, 3))
  g.setAttribute("normal", new THREE.BufferAttribute(p.normal, 3))
  if (p.uv) g.setAttribute("uv", new THREE.BufferAttribute(p.uv, 2))
  return g
}

/** Nearly every edge is shared by two faces turned the same way, outwards, as around a volume. */
export function closed(g: THREE.BufferGeometry): boolean {
  const { position } = g.attributes
  const corners = new Map<string, number>()
  const ids = Array.from({ length: position.count }, (_, i) => {
    const key = [position.getX(i), position.getY(i), position.getZ(i)]
      .map((v) => Math.round(v * 1000))
      .join(" ")
    const id = corners.get(key) ?? corners.size
    corners.set(key, id)
    return id
  })
  const count = g.index?.count ?? position.count
  const at = (i: number) => ids[g.index ? g.index.getX(i) : i]
  /** By edge, the faces that go along it less those that come back. */
  const edges = new Map<number, number>()
  let total = 0
  let volume = 0
  const p = [0, 1, 2].map(() => new THREE.Vector3())
  for (let i = 0; i + 2 < count; i += 3) {
    p.forEach((v, k) =>
      v.fromBufferAttribute(position, g.index ? g.index.getX(i + k) : i + k)
    )
    volume += p[0].dot(p[1].cross(p[2]))
    for (const [k, n] of [
      [0, 1],
      [1, 2],
      [2, 0],
    ]) {
      const [a, b] = [at(i + k), at(i + n)]
      if (a === b) continue
      const key = Math.min(a, b) * corners.size + Math.max(a, b)
      edges.set(key, (edges.get(key) ?? 0) + (a < b ? 1 : -1))
      total++
    }
  }
  let open = 0
  for (const n of edges.values()) open += Math.abs(n)
  return volume > 0 && open < total * 0.05
}

/** Most of its roof is under the rooms of the floor above: they were added over it. */
export function roofCovered(
  pieces: Pick<ModelPiece, "layer" | "geometry">[],
  above: Point[][]
): boolean {
  const [a, b, c] = [0, 1, 2].map(() => new THREE.Vector3())
  let [under, all] = [0, 0]
  for (const { layer, geometry: g } of pieces) {
    if (layer !== "roof") continue
    const { position } = g.attributes
    const count = g.index?.count ?? position.count
    for (let i = 0; i + 2 < count; i += 3) {
      ;[a, b, c].forEach((v, k) =>
        v.fromBufferAttribute(position, g.index ? g.index.getX(i + k) : i + k)
      )
      // Seen from above.
      const size =
        Math.abs((b.x - a.x) * (c.z - a.z) - (b.z - a.z) * (c.x - a.x)) / 2
      const at: Point = [(a.x + b.x + c.x) / 3, (a.z + b.z + c.z) / 3]
      all += size
      if (above.some((poly) => inside(poly, at))) under += size
    }
  }
  return under > all / 2
}

const drawable = (map: THREE.Texture | null) => {
  const image = map?.image as { width?: number } | undefined
  return image?.width ? map : null
}

/** The model of a floor as a file that holds everything it shows. */
export async function fileOf(parts: LevelParts): Promise<Blob> {
  const [{ GLTFExporter }, { mergeVertices }] = await Promise.all([
    import("three/addons/exporters/GLTFExporter.js"),
    import("three/addons/utils/BufferGeometryUtils.js"),
  ])
  const root = new THREE.Group()
  const put = (name: string, own: Part[]) => {
    const g = new THREE.Group()
    g.name = name
    root.add(g)
    for (const p of own)
      g.add(
        new THREE.Mesh(
          mergeVertices(geometryOf(p), 1e-4),
          new THREE.MeshStandardMaterial({
            color: p.color,
            map: drawable(p.map),
            transparent: p.opacity < 1,
            opacity: p.opacity,
            roughness: 0.9,
            side: THREE.DoubleSide,
          })
        )
      )
    return g
  }
  for (const layer of LAYERS) put(layer, parts[layer])
  parts.pieces.forEach((p, n) => {
    put(pieceKind(n), p.parts).userData = { title: p.name }
  })
  const file = await new GLTFExporter().parseAsync(root, {
    binary: true,
    maxTextureSize: 1024,
  })
  return new Blob([file as ArrayBuffer], { type: "model/gltf-binary" })
}

async function read(id: string) {
  const file = await homeModel(id)
  if (!file) return known.set(id, null)
  const { GLTFLoader } = await import("three/addons/loaders/GLTFLoader.js")
  const { scene } = await new GLTFLoader().parseAsync(file, "")
  scene.updateMatrixWorld(true)
  const found: ModelPiece[] = []
  const keep = (
    root: THREE.Object3D | undefined,
    layer: ModelPiece["layer"],
    piece?: ModelPiece["piece"]
  ) =>
    root?.traverse((o) => {
      const m = o as THREE.Mesh<
        THREE.BufferGeometry,
        THREE.MeshStandardMaterial
      >
      if (!m.isMesh) return
      found.push({
        layer,
        color: `#${m.material.color.getHexString()}`,
        opacity: m.material.transparent ? m.material.opacity : 1,
        map: m.material.map,
        geometry: m.geometry,
        solid: layer === "shell" && closed(m.geometry),
        ...(piece && { piece }),
      })
    })
  for (const layer of LAYERS) keep(scene.getObjectByName(layer), layer)
  scene.traverse((o) => {
    if (isPiece(o.name))
      keep(o, "piece", {
        kind: o.name,
        name: String((o.userData as { title?: string }).title ?? ""),
      })
  })
  known.set(id, found)
}

function wantedBy(plan: HomePlan | null | undefined) {
  if (!plan) return { kit: false, models: [] }
  const levels = plan.buildings.flatMap((b) => b.levels)
  const kit = [plan.site, ...levels].some((l) =>
    l.items.some((i) => fromKit(i.kind))
  )
  const models = levels.flatMap((l) => (l.model ? [l.model] : []))
  return { kit, models }
}

/** What the plan shows is there, all of it. */
export function allRead(plan: HomePlan) {
  const { kit, models } = wantedBy(plan)
  return (!kit || kitReady()) && models.every((id) => modelOf(id))
}

/** What the plan shows is read, or will not be. */
export function useModels(plan: HomePlan | null | undefined): boolean {
  const { kit, models } = wantedBy(plan)
  const wanted = `${kit ? "kit" : ""} ${models.join(" ")}`
  const [done, setDone] = useState("")
  useEffect(() => {
    let gone = false
    const [first, ...ids] = wanted.split(" ")
    const tasks = ids
      .filter((id) => id && !known.has(id))
      .map((id) => {
        const one =
          reading.get(id) ??
          read(id)
            .then(() => {})
            // The network: tried again with the next page.
            .catch((e) => console.warn("3D model", e))
            .finally(() => reading.delete(id))
        reading.set(id, one)
        return one
      })
    if (first) tasks.push(loadKit())
    void Promise.all(tasks).then(() => !gone && setDone(wanted))
    return () => {
      gone = true
    }
  }, [wanted])
  return (
    done === wanted ||
    ((!kit || kitReady()) && models.every((id) => known.has(id)))
  )
}
