import * as THREE from "three"
import { wholeEnergyLayout, type Place } from "@/lib/home-energy"
import { boxOf, levelBox, type HomePlan } from "@/lib/home-plan"
import { energyThings } from "./energy-lines"
import { House } from "./house"
import { Paint } from "./paint"
import { styleOf } from "./styles"

// The home as one file for the mobile app, which draws it by itself: what the plan is made of here,
// put together by floor, room and matter. Neither the devices nor the names are in it: the app gets
// them from the plan, as the user may see them. The app reads it in `ui/home3d/SceneFile.kt`.

/** One more when the app needs the files made again. */
const FORMAT = 7
const MAX_PICTURE = 1024

/** What a mesh is, for the app. */
export type Role = {
  /** Its frame: "site", a building, or a floor (`roof-<building>` over the last one); "energy": on the land,
   * shown with the energy. */
  frame?: string
  kind?: "matter" | "glass" | "halo" | "spot"
  /** Linear. */
  color?: [number, number, number]
  alpha?: number
  rough?: number
  /** How the surface is drawn (see `paint.ts`). */
  grain?: number
  /** The room whose lamps light it. */
  room?: string
  /** The piece of furniture it is, when that one shows a device. */
  item?: string
  part?:
    | "lawn"
    | "roof"
    | "gable"
    | "open"
    | "plain"
    // Those of the devices (`devices-file.ts`).
    | "glow"
    | "led"
    | "screen"
    | "fire"
    | "slats"
    | "rise"
    // Those of the energy.
    | "meter"
    | "battery"
    | "panels"
    | "charge"
  /** The snow and the rain fall on it. */
  weather?: boolean
  /** The height a part goes up from, to the ceiling. */
  from?: number
  /** An outside wall: where it looks, and whether it is what stays of it once hidden. */
  wall?: { out: [number, number]; foot: boolean }
  /** Cut to see inside the floor; `solid`: its inside shows full. */
  cut?: boolean
  solid?: boolean
  /** A part of an imported floor that comes or goes when it is cut (see `CutawayRecord`). What only
   * shows then is also "plain": the apps of before leave it aside. */
  cutaway?: { as: "up" | "down" | "whole"; out?: [number, number] }
  /** The ground of an imported home, in the place of the lawn; "patch": what fills it where the house
   * next door is hidden, on a floor seen alone (also "plain", as above). */
  land?: "ground" | "patch"
  /** Seen from both sides. */
  both?: boolean
  shadow?: boolean
  map?: THREE.Texture
}

export type Lump = {
  role: Role
  at: number[]
  normal: number[]
  uv: number[]
  index: number[]
  /** The points put already, for what comes without an index. */
  seen: Map<string, number>
}

const three = (v: number) => Math.round(v * 1000) / 1000

const hash = (text: string) => {
  let [a, b] = [0xdeadbeef, 0x41c6ce57]
  for (let i = 0; i < text.length; i++) {
    const c = text.charCodeAt(i)
    a = Math.imul(a ^ c, 2654435761)
    b = Math.imul(b ^ c, 1597334677)
  }
  a =
    Math.imul(a ^ (a >>> 16), 2246822507) ^
    Math.imul(b ^ (b >>> 13), 3266489909)
  b =
    Math.imul(b ^ (b >>> 16), 2246822507) ^
    Math.imul(a ^ (a >>> 13), 3266489909)
  const hex = (n: number) => (n >>> 0).toString(16).padStart(8, "0")
  return hex(a) + hex(b)
}

/** What the file of a plan shows: the same while only names or devices change. */
export function sceneKey(plan: HomePlan): string {
  const items = (l: { items: HomePlan["site"]["items"] }) =>
    l.items.map(({ device_id, ...i }) => ({
      ...i,
      aim: undefined,
      linked: device_id !== undefined,
    }))
  const drawn = [
    plan.site.w,
    plan.site.d,
    // With the places of the buildings, all that the energy is laid out from: its own figures may
    // differ by a hair from one browser to another.
    plan.site.north,
    items(plan.site),
    plan.buildings.map((b) => [
      b.id,
      b.x,
      b.y,
      b.rot,
      b.roof,
      b.ground,
      b.levels.map((l) => [
        l.id,
        l.h,
        l.slab,
        l.model,
        l.built,
        l.openings,
        l.rooms.map((r) => [r.id, r.poly, r.out, r.floor, r.cover]),
        items(l),
      ]),
    ]),
  ]
  return `${FORMAT}-${hash(JSON.stringify(drawn))}`
}

const isMesh = (
  o: THREE.Object3D
): o is THREE.Mesh<THREE.BufferGeometry, THREE.Material> =>
  (o as THREE.Mesh).isMesh

/** What the materials of the home say. */
function matterOf(
  m: THREE.Mesh<THREE.BufferGeometry, THREE.Material>
): Role | null {
  const { material } = m
  if (!material.visible) return null
  if (material instanceof THREE.ShaderMaterial) return { kind: "halo" }
  if (material instanceof THREE.MeshBasicMaterial)
    // The inside of the walls is drawn by the app; what is left is the shadow under the furniture.
    return material.map ? { kind: "spot" } : null
  if (!(material instanceof THREE.MeshStandardMaterial)) return null
  const { color, map, opacity, roughness, transparent, defines } = material
  const glass = transparent && opacity < 1
  return {
    kind: glass ? "glass" : "matter",
    color: [three(color.r), three(color.g), three(color.b)],
    rough: three(roughness),
    ...(glass && { alpha: three(opacity) }),
    ...(!!defines?.GRAIN && { grain: defines.GRAIN as number }),
    ...(map && { map }),
    ...(material.side === THREE.DoubleSide && { both: true }),
    ...(m.castShadow && { shadow: true }),
  }
}

/** What the objects stand for: said by itself or by what holds it. */
function rolesOf(house: House) {
  const roles = new Map<THREE.Object3D, Role>()
  const say = (o: THREE.Object3D, role: Role) =>
    roles.set(o, { ...roles.get(o), ...role })
  if (house.land) say(house.land.g, { frame: "site", weather: true })
  for (const { o } of house.outside) say(o, { weather: true })
  for (const x of house.gardens) {
    if (x.ground) say(x.g, { land: "ground" })
    say(x.patch, { land: "patch", part: "plain" })
  }
  for (const b of house.buildings.values()) {
    say(b.G, { frame: b.b.id })
    say(b.lawn, { part: "lawn" })
    for (const g of b.gables) say(g, { part: "gable" })
    for (const l of b.levels) say(l.g, { frame: l.id })
  }
  for (const r of house.roofs) say(r.g, { part: "roof" })
  for (const h of house.holes) {
    say(h.open, { part: "open" })
    say(h.plain, { part: "plain" })
  }
  for (const w of house.walls) {
    const out: [number, number] = [three(w.out.x), three(w.out.z)]
    say(w.full, { wall: { out, foot: false } })
    say(w.foot, { wall: { out, foot: true } })
  }
  for (const { o, out, as, plug } of house.cutaways)
    if (!plug)
      say(o, {
        cutaway: { as, ...(out && { out: [three(out.x), three(out.z)] }) },
        ...(as !== "whole" && { part: "plain" }),
      })
  for (const r of house.rooms.values()) {
    say(r.floor, { room: r.id })
    say(r.halo, { room: r.id })
  }
  for (const [id, i] of house.items)
    say(i.o, {
      ...(i.roomId && { room: i.roomId }),
      ...(i.item.device_id !== undefined && { item: id }),
    })
  return roles
}

const ENERGY = "energy"

/** What stands on the land for the energy. */
function energyLumps(
  paint: Paint,
  layout: ReturnType<typeof wholeEnergyLayout>
) {
  if (!layout) return []
  const land = new THREE.Group()
  const roles = new Map<THREE.Object3D, Role>([[land, { frame: ENERGY }]])
  const { charge, ...things } = energyThings(paint, layout)
  for (const [part, o] of Object.entries(things))
    if (o) {
      land.add(o)
      roles.set(o, { part: part as "meter" })
    }
  if (charge) roles.set(charge, { part: "charge" })
  return lumpsOf(land, roles)
}

const LONGEST = 65_000

/** The meshes that are the same matter at the same place, put together. */
export function lumpsOf(
  scene: THREE.Object3D,
  roles: Map<THREE.Object3D, Role>
): Lump[] {
  const lumps = new Map<string, Lump>()
  const textures = new Map<THREE.Texture, number>()
  scene.updateMatrixWorld(true)
  const into = new THREE.Matrix4()
  const turned = new THREE.Matrix3()
  const p = new THREE.Vector3()
  const n = new THREE.Vector3()
  scene.traverse((m) => {
    if (!isMesh(m)) return
    const matter = matterOf(m)
    if (!matter) return
    let role: Role = { ...matter }
    if (m.userData.cut || m.userData.over) {
      role.cut = true
      role.solid = (m.material as THREE.Material).side === THREE.FrontSide
    }
    let frame: THREE.Object3D | null = m
    for (; frame; frame = frame.parent) {
      role = { ...roles.get(frame), ...role }
      if (role.frame) break
    }
    if (!frame) return
    const { map, ...plain } = role
    if (map && !textures.has(map)) textures.set(map, textures.size)
    const key = JSON.stringify([plain, map && textures.get(map)])
    const g = m.geometry
    const at = g.attributes.position
    const normal = g.attributes.normal as THREE.BufferAttribute | undefined
    const uv = g.attributes.uv as THREE.BufferAttribute | undefined
    const named = !!map || role.kind === "spot"
    into.copy(frame.matrixWorld).invert().multiply(m.matrixWorld)
    turned.getNormalMatrix(into)
    const mirrored = into.determinant() < 0
    let lump = lumps.get(key)
    if (!lump)
      lumps.set(
        key,
        (lump = {
          role,
          at: [],
          normal: [],
          uv: [],
          index: [],
          seen: new Map(),
        })
      )
    const own = lump
    const put = (i: number) => {
      p.fromBufferAttribute(at, i).applyMatrix4(into)
      if (normal)
        n.fromBufferAttribute(normal, i).applyMatrix3(turned).normalize()
      else n.set(0, 1, 0)
      own.at.push(p.x, p.y, p.z)
      own.normal.push(n.x, n.y, n.z)
      if (named) own.uv.push(uv?.getX(i) ?? 0, uv?.getY(i) ?? 0)
      return own.at.length / 3 - 1
    }
    const count = g.index?.count ?? at.count
    const from = g.drawRange.start
    const known = new Map<number, number>()
    const corner = (k: number) => {
      const i = g.index ? g.index.getX(k) : k
      if (g.index) {
        let c = known.get(i)
        if (c === undefined) known.set(i, (c = put(i)))
        return c
      }
      // Without an index, the corners of its triangles are often the same points.
      const near = [at.getX(i), at.getY(i), at.getZ(i)].map(three)
      const face = normal
        ? [normal.getX(i), normal.getY(i), normal.getZ(i)]
        : []
      const word = [
        m.id,
        ...near,
        ...face.map((v) => Math.round(v * 100)),
        ...(named ? [uv?.getX(i), uv?.getY(i)] : []),
      ].join()
      let c = own.seen.get(word)
      if (c === undefined) own.seen.set(word, (c = put(i)))
      return c
    }
    const order = mirrored ? [0, 2, 1] : [0, 1, 2]
    for (let k = from; k + 2 < count; k += 3)
      for (const o of order) own.index.push(corner(k + o))
    own.seen.clear()
    // Kept under the size a short index reaches.
    if (own.at.length / 3 > LONGEST / 2) {
      lumps.delete(key)
      lumps.set(`${key} ${lumps.size}`, own)
    }
  })
  return [...lumps.values()].filter((l) => l.index.length)
}

/** The picture of a texture, as a file. */
async function pictureOf(map: THREE.Texture): Promise<Uint8Array | null> {
  const image = map.image as
    (CanvasImageSource & { width: number; height: number }) | null
  if (!image?.width) return null
  const k = Math.min(1, MAX_PICTURE / Math.max(image.width, image.height))
  const c = document.createElement("canvas")
  c.width = Math.max(1, Math.round(image.width * k))
  c.height = Math.max(1, Math.round(image.height * k))
  c.getContext("2d")!.drawImage(image, 0, 0, c.width, c.height)
  const file = await new Promise<Blob | null>((done) =>
    c.toBlob(done, "image/jpeg", 0.85)
  )
  return file && new Uint8Array(await file.arrayBuffer())
}

type View = { byteOffset: number; byteLength: number; byteStride?: number }

/** The parts of a binary glTF file (its points as `KHR_mesh_quantization` allows). */
class Parts {
  readonly views: View[] = []
  readonly accessors: object[] = []
  private readonly bytes: Uint8Array[] = []
  length = 0

  view(data: Uint8Array, byteStride?: number) {
    this.views.push({
      byteOffset: this.length,
      byteLength: data.byteLength,
      ...(byteStride && { byteStride }),
    })
    const pad = (4 - (data.byteLength % 4)) % 4
    this.bytes.push(data, new Uint8Array(pad))
    this.length += data.byteLength + pad
    return this.views.length - 1
  }

  accessor(
    data: Int16Array | Int8Array | Uint32Array | Uint16Array | Float32Array,
    about: object,
    stride?: number
  ) {
    const bufferView = this.view(
      new Uint8Array(data.buffer, data.byteOffset, data.byteLength),
      stride
    )
    this.accessors.push({ bufferView, ...about })
    return this.accessors.length - 1
  }

  /** The file: its description, then the bytes. */
  file(described: object) {
    const text = new TextEncoder().encode(JSON.stringify(described))
    const long = Math.ceil(text.length / 4) * 4
    const out = new Uint8Array(12 + 8 + long + 8 + this.length)
    const words = new DataView(out.buffer)
    const word = (at: number, ...values: number[]) =>
      values.forEach((v, i) => words.setUint32(at + 4 * i, v, true))
    word(0, 0x46546c67, 2, out.length, long, 0x4e4f534a)
    out.fill(0x20, 20, 20 + long)
    out.set(text, 20)
    word(20 + long, this.length, 0x004e4942)
    let at = 28 + long
    for (const b of this.bytes) {
      out.set(b, at)
      at += b.length
    }
    return out
  }
}

/** A mesh, its points as shorts over its size. */
function put(parts: Parts, l: Lump) {
  const count = l.at.length / 3
  const lo = [Infinity, Infinity, Infinity]
  const hi = [-Infinity, -Infinity, -Infinity]
  l.at.forEach((v, i) => {
    lo[i % 3] = Math.min(lo[i % 3], v)
    hi[i % 3] = Math.max(hi[i % 3], v)
  })
  const translation = lo.map((v, k) => (v + hi[k]) / 2)
  const scale = lo.map((v, k) => Math.max(1e-6, (hi[k] - v) / 65_534))
  const at = new Int16Array(count * 4)
  const normal = new Int8Array(count * 4)
  for (let i = 0; i < count; i++)
    for (let k = 0; k < 3; k++) {
      at[4 * i + k] = Math.round((l.at[3 * i + k] - translation[k]) / scale[k])
      normal[4 * i + k] = Math.round(l.normal[3 * i + k] * 127)
    }
  const short = count <= 0xffff
  const half = lo.map((v, k) => Math.round((hi[k] - v) / scale[k] / 2))
  return {
    translation,
    scale,
    primitive: {
      attributes: {
        POSITION: parts.accessor(
          at,
          {
            componentType: 5122,
            count,
            type: "VEC3",
            min: half.map((v) => -v),
            max: half,
          },
          8
        ),
        NORMAL: parts.accessor(
          normal,
          { componentType: 5120, normalized: true, count, type: "VEC3" },
          4
        ),
        ...(l.uv.length && {
          TEXCOORD_0: parts.accessor(new Float32Array(l.uv), {
            componentType: 5126,
            count,
            type: "VEC2",
          }),
        }),
      },
      indices: parts.accessor(
        short ? new Uint16Array(l.index) : new Uint32Array(l.index),
        {
          componentType: short ? 5123 : 5125,
          count: l.index.length,
          type: "SCALAR",
        }
      ),
    },
  }
}

/** Where things are, for what the app adds: the labels, the lamps, the views. */
function placesOf(
  house: House,
  plan: HomePlan,
  energy: ReturnType<typeof wholeEnergyLayout>
) {
  const flat = (v: THREE.Vector3) => v.toArray().map(three)
  const at = (p: Place) => p.map(three)
  return {
    format: FORMAT,
    ...(energy && {
      energy: {
        building: energy.building,
        paths: Object.fromEntries(
          Object.entries(energy.paths).map(([k, way]) => [k, way.map(at)])
        ),
        labels: Object.fromEntries(
          Object.entries(energy.labels).map(([k, p]) => [k, at(p)])
        ),
      },
    }),
    buildings: [...house.buildings.values()].map((b) => ({
      id: b.b.id,
      box: [b.box.x0, b.box.y0, b.box.x1, b.box.y1],
      high: three(b.high),
      low: b.low,
      levels: b.levels.map((l) => {
        const own = l.level && levelBox(l.level)
        return {
          id: l.id,
          rank: l.rank,
          z: l.z,
          ...(l.level && { h: l.level.h }),
          ...(own && { box: [own.x0, own.y0, own.x1, own.y1] }),
        }
      }),
    })),
    rooms: [...house.rooms.values()].map((r) => {
      const poly = r.room?.poly
      const box = poly
        ? boxOf(poly)!
        : { x0: 0, y0: 0, x1: plan.site.w, y1: plan.site.d }
      return {
        id: r.id,
        frame: r.levelId ?? "site",
        at: flat(r.at),
        box: [box.x0, box.y0, box.x1, box.y1],
        // Its corners get darker.
        corners: r.lamps.box.value.z > r.lamps.box.value.x,
        // How far its lamps reach, squared.
        ...(r.lamps.cut.value < 1e5 && { reach: r.lamps.cut.value }),
      }
    }),
    items: [...house.items].flatMap(([id, i]) => {
      if (i.item.device_id === undefined) return []
      const box = house.boundsOf(i.o)
      if (box.isEmpty()) return []
      const into = new THREE.Matrix4().copy(i.g.matrixWorld).invert()
      box.applyMatrix4(into)
      return [
        {
          id,
          frame: i.levelId ?? "site",
          room: i.roomId,
          lo: flat(box.min),
          hi: flat(box.max),
        },
      ]
    }),
  }
}

/** Puts the home in a file. The models it shows are read already (`useModels`). */
export async function sceneFile(
  plan: HomePlan
): Promise<Uint8Array<ArrayBuffer>> {
  const paint = new Paint(styleOf("real"))
  const house = new House(new THREE.Scene(), paint)
  house.setSite(plan.site)
  house.setBuildings(plan.buildings)
  house.settleGardens()
  const energy = wholeEnergyLayout(plan)
  const lumps = [
    ...lumpsOf(house.scene, rolesOf(house)),
    ...energyLumps(paint, energy),
  ]
  const parts = new Parts()
  const images: object[] = []
  const pictures = new Map<THREE.Texture, number | undefined>()
  const nodes: object[] = []
  const meshes: object[] = []
  for (const l of lumps) {
    const { map, ...role } = l.role
    if (map && !pictures.has(map)) {
      const picture = await pictureOf(map)
      if (picture)
        images.push({ bufferView: parts.view(picture), mimeType: "image/jpeg" })
      pictures.set(map, picture ? images.length - 1 : undefined)
    }
    const image = map && pictures.get(map)
    // Its picture could not be drawn: its colour is left.
    if (image === undefined && role.kind !== "spot") l.uv = []
    const { primitive, translation, scale } = put(parts, l)
    meshes.push({ primitives: [primitive] })
    const repeat = map && [...map.repeat.toArray(), ...map.offset.toArray()]
    nodes.push({
      mesh: meshes.length - 1,
      translation,
      scale,
      extras: {
        ...role,
        ...(image !== undefined && { image, repeat, flip: map!.flipY }),
      },
    })
  }
  const places = placesOf(house, plan, energy)
  paint.dispose()
  return fileOf(parts, nodes, meshes, images, places)
}

function fileOf(
  parts: Parts,
  nodes: object[],
  meshes: object[],
  images: object[] = [],
  extras: object = {}
) {
  return parts.file({
    asset: { version: "2.0", generator: "Breezone", extras },
    extensionsUsed: ["KHR_mesh_quantization"],
    extensionsRequired: ["KHR_mesh_quantization"],
    scene: 0,
    scenes: [{ nodes: nodes.map((_, i) => i) }],
    nodes,
    meshes,
    accessors: parts.accessors,
    bufferViews: parts.views.map((v) => ({ buffer: 0, ...v })),
    buffers: [{ byteLength: parts.length }],
    ...(images.length && { images }),
  })
}

/** The models of the devices, one frame by look: they come with the app (`web/scripts/home3d-devices.mjs`). */
export function lumpsFile(lumps: Lump[]) {
  const parts = new Parts()
  const nodes: object[] = []
  const meshes: object[] = []
  for (const l of lumps) {
    const { primitive, translation, scale } = put(parts, l)
    meshes.push({ primitives: [primitive] })
    nodes.push({
      mesh: meshes.length - 1,
      translation,
      scale,
      extras: l.role,
    })
  }
  return fileOf(parts, nodes, meshes)
}
