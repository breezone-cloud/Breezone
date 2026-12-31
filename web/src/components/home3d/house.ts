import * as THREE from "three"
import {
  SLID,
  altitudes,
  boxOf,
  buildingBox,
  indoor,
  inside,
  levelBox,
  middle,
  normalize,
  openingHeights,
  openingMiddle,
  railsOf,
  rectangle,
  roomAt,
  uncovered,
  wallRuns,
  type Box,
  type HomePlan,
  type PlanBuilding,
  type PlanItem,
  type PlanLevel,
  type PlanRoom,
  type Point,
  type WallRun,
} from "@/lib/home-plan"
import { buildFurniture, FLAT, modelBox } from "./furniture"
import { CUT, descents, lowered, type Descent } from "@/lib/model-cutaway"
import { isPiece, type Part } from "@/lib/model-import"
import { LYING } from "@/lib/model-land"
import {
  cutawayOf,
  geometryOf,
  modelFor,
  modelOf,
  roofCovered,
  surroundingsOf,
  type Cutaway,
  type ModelPiece,
  type Surroundings,
} from "./level-models"
import { itemAims, type LiveLook } from "./looks"
import type { Lamp } from "./models"
import {
  haloMaterial,
  lampUniforms,
  remove,
  type LampUniforms,
  type Paint,
  type Painted,
} from "./paint"

const WALL = "#dfe4f3"
const SLAB = "#39456f"
/** Where the walls of an imported floor are cut. */
const SECTION = "#4a5166"
const RAIL = "#cfd6ea"
/** The walls between rooms are cut there, to see over them. */
const LOW = 1.05
/** How much the walls of an imported floor before the rooms show, and their top. */
const [VEIL, EDGE] = [0.1, 0.4]
/** The outside is a step under the floor. */
const STEP = -0.18

type Triple = [number, number, number]

const FLOOR: Record<string, string> = {
  wood: "#9a7350",
  tile: "#8d95a8",
  concrete: "#59627a",
  deck: "#8a7357",
  grass: "#3f7a5c",
}

/** An opening of the model is still on the plan, where it was. */
const holds = (l: PlanLevel, o: PlanLevel["openings"][number]) =>
  l.openings.some(
    (x) =>
      x.kind === o.kind &&
      x.axis === o.axis &&
      x.at === o.at &&
      x.from === o.from &&
      x.w === o.w
  )

/** A wall the lamps of a room shine on, from a height to another; `off`: in the room. */
type Lit = { a: Point; b: Point; from?: number; h: number; off: number }

const middleOf = (a: Point, b: Point): Point => [
  (a[0] + b[0]) / 2,
  (a[1] + b[1]) / 2,
]

/** A room as it is built: what its lamps light. */
export type RoomRecord = {
  id: string
  /** None: the land. */
  room: PlanRoom | null
  levelId: string | null
  /** The frame of its floor. */
  g: THREE.Group
  floor: Painted
  halo: THREE.Mesh<THREE.BufferGeometry, THREE.ShaderMaterial>
  lamps: LampUniforms
  /** Where its name goes. */
  at: THREE.Vector3
  /** What stands in it. */
  stuff: Painted[]
}

export type ItemRecord = {
  item: PlanItem
  levelId: string | null
  o: THREE.Group
  g: THREE.Group
  roomId: string
  /** It came with a file, outside its home. */
  garden: boolean
  /** It hides nothing of a floor seen alone. */
  low: boolean
  /** The light around a car that charges. */
  charge?: THREE.Mesh<THREE.PlaneGeometry, THREE.MeshBasicMaterial>
}

/** An outside wall: down to its foot while it hides the inside. */
type WallRecord = {
  levelId: string
  full: THREE.Group
  foot: THREE.Group
  out: THREE.Vector3
}

/** The 3D model of an imported floor. */
export type ModelRecord = {
  levelId: string
  /** What it is made of, and the frames that hold it. */
  groups: THREE.Group[]
  /** What is over it does not show. */
  cut: THREE.Plane
  /** What is under it does not show. */
  over: THREE.Plane
  /** Its outside walls were found: they stand behind the rooms. */
  stands: boolean
}

/** When a part of an imported floor shows. `out`: where the outside wall it goes with looks. */
export type CutawayRecord = {
  levelId: string
  o: THREE.Object3D
  out?: THREE.Vector3
  /** "up", "down": the floor is cut and that wall stands, or not (none: it never does); "whole":
   * the floor is not cut, or that wall stands. */
  as: "up" | "down" | "whole"
  /** It closes an opening. */
  plug?: boolean
}

export type LevelRecord = {
  id: string
  buildingId: string
  level: PlanLevel | null
  /** From the ground floor: 0, 1 above, -1 under. */
  rank: number
  z: number
  g: THREE.Group
  /** Where it goes in this view. */
  to: number
}

export type BuildingRecord = {
  b: PlanBuilding
  G: THREE.Group
  hit: THREE.Mesh
  lawn: Painted
  box: Box
  /** The top of its last floor. */
  high: number
  low: number
  levels: LevelRecord[]
  gables: THREE.Object3D[]
}

/** What the plan is made of in the scene. */
export class House {
  readonly scene: THREE.Scene
  readonly p: Paint
  readonly warm = { value: 1 }
  readonly buildings = new Map<string, BuildingRecord>()
  readonly levels = new Map<string, LevelRecord>()
  readonly rooms = new Map<string, RoomRecord>()
  readonly items = new Map<string, ItemRecord>()
  walls: WallRecord[] = []
  /** The walls with their openings, and the same without. */
  holes: { levelId: string; open: THREE.Group; plain: THREE.Group }[] = []
  /** What stops the light of the lamps and never shows (`plain`: a closed opening). */
  blockers: { levelId: string; mesh: THREE.Mesh; plain: boolean }[] = []
  models: ModelRecord[] = []
  cutaways: CutawayRecord[] = []
  /** Those over a part of a floor; what covers the last one is a floor of its own. */
  roofs: { levelId: string; g: THREE.Group }[] = []
  /** What a file draws around its home; `ground`: with its land. */
  gardens: {
    levelId: string
    buildingId: string
    g: THREE.Group
    /** What stands on its ground: it would hide a floor seen alone. */
    tall: THREE.Group
    /** The ground in place of the house next door, when that one is hidden. */
    patch: THREE.Group
    ground: boolean
  }[] = []
  /** What the snow and the rain fall on, but the land and its furniture. */
  outside: { levelId: string; o: THREE.Object3D }[] = []
  land: { g: THREE.Group; room: RoomRecord; own: Painted[] } | null = null
  site: HomePlan["site"] | null = null
  private sizes = new Map<string, THREE.Box3>()
  private blocker?: THREE.MeshBasicMaterial

  constructor(scene: THREE.Scene, paint: Paint) {
    this.scene = scene
    this.p = paint
  }

  dispose() {
    for (const id of [...this.buildings.keys()]) this.raze(id)
    remove(this.land?.g)
    this.blocker?.dispose()
  }

  /** What a piece of furniture spans before it is scaled; `model`: the 3D model of its floor. */
  size(kind: string, model?: string) {
    if (!isPiece(kind)) model = undefined
    const key = model ? `${model} ${kind}` : kind
    let box = this.sizes.get(key)
    if (!box) {
      if (model) {
        box = new THREE.Box3()
        for (const p of this.partsOf(kind, model)) {
          p.geometry.computeBoundingBox()
          box.union(p.geometry.boundingBox!)
        }
      } else box = modelBox(this.p, kind)
      // Empty while its model is being read.
      if (!model || !box.isEmpty()) this.sizes.set(key, box)
    }
    return box
  }

  private partsOf(kind: string, model: string | undefined) {
    return (modelOf(model) ?? []).filter((p) => p.piece?.kind === kind)
  }

  /** A piece of furniture that came with the 3D file of its floor. */
  private imported(kind: string, model: string | undefined) {
    const o = new THREE.Group()
    for (const { geometry, color, map, opacity } of this.partsOf(kind, model)) {
      const m = new THREE.Mesh(geometry, this.p.imported(color, map, opacity))
      m.castShadow = opacity > 0.6
      m.receiveShadow = true
      o.add(m)
    }
    return o
  }

  // ---------- The land ----------

  /** Builds the land again when it changed. */
  setSite(site: HomePlan["site"]) {
    const old = this.site
    if (old === site) return false
    this.site = site
    if (old && old.w === site.w && old.d === site.d && old.items === site.items)
      return false
    remove(this.land?.g)
    for (const [id, i] of this.items) if (!i.levelId) this.items.delete(id)
    const g = new THREE.Group()
    this.scene.add(g)
    const { w, d } = site
    const ground: Painted = new THREE.Mesh(
      new THREE.BoxGeometry(w, 0.3, d),
      this.p.material(FLOOR.grass)
    )
    ground.position.set(w / 2, -0.36, d / 2)
    ground.receiveShadow = true
    g.add(ground)
    const hedge = (l: number, k: number, x: number, z: number) =>
      this.p.box(g, [l, 0.7, k], [x, -0.21, z], "#2f6b4c")
    const hedges = [
      hedge(w, 0.45, w / 2, 0.22),
      hedge(0.45, d, 0.22, d / 2),
      hedge(0.45, d, w - 0.22, d / 2),
    ]
    const room = this.lamplit(
      "site",
      null,
      null,
      g,
      ground,
      rectangle(0, 0, w, d),
      []
    )
    this.land = { g, room, own: [ground, ...hedges] }
    this.rooms.set("site", room)
    for (const i of site.items) this.furnish(i, null, g)
    return true
  }

  // ---------- The buildings ----------

  /** The land of a file in the place of the plain one. */
  showLand() {
    const drawn = this.gardens.some((x) => x.ground)
    for (const m of this.land?.own ?? []) m.material.visible = !drawn
  }

  /** What is around the buildings put on the land, for the file of the mobile app. */
  settleGardens() {
    const land = this.land?.g
    if (!land) return
    this.showLand()
    for (const { b, G } of this.buildings.values()) {
      G.position.set(b.x, 0, b.y)
      G.rotation.y = (-b.rot * Math.PI) / 180
      G.updateMatrixWorld(true)
      // Its ground stays with it: the app shows it under a floor seen alone.
      for (const x of this.gardens)
        if (x.buildingId === b.id) land.attach(x.ground ? x.tall : x.g)
      for (const i of this.items.values())
        if (
          i.garden &&
          !i.low &&
          i.item.device_id === undefined &&
          i.g.parent === G
        )
          land.attach(i.o)
      G.position.set(0, 0, 0)
      G.rotation.y = 0
    }
  }

  /** Builds again the buildings that changed. The floors that are new. */
  setBuildings(buildings: PlanBuilding[]): Set<string> {
    const built = new Set<string>()
    const kept = new Set(buildings.map((b) => b.id))
    for (const id of [...this.buildings.keys()])
      if (!kept.has(id)) this.raze(id)
    for (const b of buildings) {
      const known = this.buildings.get(b.id)
      const old = known?.b
      if (
        known &&
        old?.levels === b.levels &&
        old.roof === b.roof &&
        old.ground === b.ground
      ) {
        known.b = b
        continue
      }
      this.raze(b.id)
      this.raise(b)
      for (const l of b.levels) built.add(l.id)
    }
    return built
  }

  private raze(id: string) {
    const r = this.buildings.get(id)
    if (!r) return
    const own = new Set(r.levels.map((l) => l.id))
    const mine = (x: { levelId: string | null }) =>
      x.levelId !== null && own.has(x.levelId)
    remove(r.G)
    this.buildings.delete(id)
    for (const l of own) this.levels.delete(l)
    for (const [k, x] of this.rooms) if (mine(x)) this.rooms.delete(k)
    for (const [k, x] of this.items) if (mine(x)) this.items.delete(k)
    this.walls = this.walls.filter((x) => !mine(x))
    this.holes = this.holes.filter((x) => !mine(x))
    this.blockers = this.blockers.filter((x) => !mine(x))
    this.models = this.models.filter((x) => !mine(x))
    this.cutaways = this.cutaways.filter((x) => !mine(x))
    this.roofs = this.roofs.filter((x) => !mine(x))
    this.outside = this.outside.filter((x) => !mine(x))
    this.gardens = this.gardens.filter((x) => !mine(x))
  }

  private raise(b: PlanBuilding) {
    const G = new THREE.Group()
    this.scene.add(G)
    const z = altitudes(b)
    const box = buildingBox(b)
    const top = z.at(-1)! + b.levels.at(-1)!.h
    const levels: LevelRecord[] = []
    const add = (
      id: string,
      level: PlanLevel | null,
      i: number,
      at: number
    ) => {
      const g = new THREE.Group()
      g.position.y = at
      G.add(g)
      const rank = i - b.ground
      const l = { id, buildingId: b.id, level, rank, z: at, g, to: at }
      levels.push(l)
      this.levels.set(id, l)
      return g
    }
    const cutaways = new Map<PlanLevel, Cutaway>()
    b.levels.forEach((level, i) => {
      const g = add(level.id, level, i, z[i])
      const rooms = normalize(indoor(level))
      const model = modelFor(level)
      const opened = model && cutawayOf(level, model, this.fills(level))
      for (const r of level.rooms)
        this.room(g, level, r, rooms, i !== b.ground, opened)
      if (!model)
        for (const run of wallRuns(rooms, level.openings))
          this.wall(g, level, run)
      if (opened) cutaways.set(level, opened)
      for (const item of level.items) this.furnish(item, level, g)
    })
    const over = add(`roof-${b.id}`, null, b.levels.length, top + 0.02)
    b.levels.forEach((level, i) => {
      const model = modelFor(level)
      // Its roof goes up with the floor above.
      if (!model) return
      const above = b.levels[i + 1] as PlanLevel | undefined
      const hidden =
        !!above &&
        roofCovered(
          model,
          above.rooms.filter((r) => !r.out).map((r) => r.poly)
        )
      const around = surroundingsOf(model, levelBox(level))
      const own = around?.model ?? model
      this.model(
        level,
        hidden ? own.filter((p) => p.layer !== "roof") : own,
        cutaways.get(level)!,
        levels[i],
        levels[i + 1]
      )
      if (around) this.garden(level.id, around, levels[i], b.id, G, box)
    })
    // Under the ground, the earth covers what the floor above does not.
    b.levels.forEach((level, i) => {
      if (i < b.ground || modelOf(level.model)) return
      const above = b.levels[i + 1] as PlanLevel | undefined
      const holder = above ? levels[i + 1] : levels.at(-1)!
      const y = z[i] + level.h - holder.z
      const left = uncovered(level, above)
      // The two slopes cover the whole of the last floor.
      if (!above && b.roof !== "flat") return
      const roof = this.roof(level.id, holder)
      for (const u of left)
        if (u.room.cover === "roof") this.flatRoof(roof, u.boxes, y)
      const terraces = left
        .filter((u) => u.room.cover === "terrace")
        .flatMap((u) => u.boxes)
      if (terraces.length)
        this.terrace(
          this.open(level.id, holder),
          terraces,
          above ? indoor(above).map((r) => r.poly) : [],
          y
        )
    })
    const highest = b.levels.at(-1)!
    const last = modelOf(highest.model) ? null : levelBox(highest)
    const gables = b.roof === "gable" && last ? this.gableRoof(over, last) : []

    const around = boxOf([
      ...rectangle(box.x0, box.y0, box.x1, box.y1),
      ...b.levels[b.ground].rooms.flatMap((r) => r.poly),
    ])!
    const lawn: Painted = new THREE.Mesh(
      new THREE.BoxGeometry(
        around.x1 - around.x0 + 7,
        0.3,
        around.y1 - around.y0 + 7
      ),
      this.p.material(FLOOR.grass)
    )
    lawn.position.set(
      (around.x0 + around.x1) / 2,
      -0.36,
      (around.y0 + around.y1) / 2
    )
    lawn.receiveShadow = true
    // Seen through at times, but wet as the rest of the ground.
    lawn.material.userData.ground = true
    G.add(lawn)
    const levelId = b.levels[b.ground].id
    this.outside.push({ levelId, o: lawn }, { levelId, o: over })
    const high = top + (gables.length ? 1.6 : 0.2)
    const hit = new THREE.Mesh(
      new THREE.BoxGeometry(box.x1 - box.x0 + 0.4, high, box.y1 - box.y0 + 0.4),
      new THREE.MeshBasicMaterial({ visible: false })
    )
    hit.position.set((box.x0 + box.x1) / 2, high / 2, (box.y0 + box.y1) / 2)
    G.add(hit)
    this.buildings.set(b.id, {
      b,
      G,
      hit,
      lawn,
      box,
      high,
      low: Math.min(0, z[0]),
      levels,
      gables,
    })
  }

  /** The outline of a room, flat on the ground. */
  private flat(poly: Point[], thick = 0) {
    const shape = new THREE.Shape(
      poly.map(([x, y]) => new THREE.Vector2(x, -y))
    )
    const g = thick
      ? new THREE.ExtrudeGeometry(shape, { depth: thick, bevelEnabled: false })
      : new THREE.ShapeGeometry(shape)
    return g.rotateX(-Math.PI / 2)
  }

  private room(
    g: THREE.Group,
    level: PlanLevel,
    r: PlanRoom,
    rooms: PlanRoom[],
    slabbed: boolean,
    /** An imported floor. */
    opened: Cutaway | null
  ) {
    const modelled = !!opened
    const kind = r.floor ?? (r.out ? "grass" : "wood")
    const floor: Painted = new THREE.Mesh(
      this.flat(r.poly),
      this.p.material(FLOOR[kind] ?? FLOOR.wood)
    )
    const boards = ["soft", "drawing"].includes(this.p.style.id)
    if (kind === "wood" && boards) floor.material.map = this.p.planks()
    floor.position.y = r.out ? STEP + 0.01 : 0.005
    floor.receiveShadow = true
    g.add(floor)
    // The model shows its own floor: this one only feels the taps.
    if (modelled) floor.material.visible = false
    else if (!r.out || slabbed) {
      const slab: Painted = new THREE.Mesh(
        this.flat(r.poly, 0.18),
        this.p.material(SLAB)
      )
      slab.position.y = r.out ? STEP - 0.18 : -0.19
      slab.castShadow = slab.receiveShadow = true
      g.add(slab)
    }
    // The walls its lamps shine on: never those of the neighbours.
    const faces: Lit[] = []
    const own = r.out ? null : rooms.find((x) => x.id === r.id)
    own?.poly.forEach((a, i) => {
      const b = own.poly[(i + 1) % own.poly.length]
      const shared = rooms.some(
        (x) =>
          x !== own &&
          x.poly.some((p, j) => {
            const q = x.poly[(j + 1) % x.poly.length]
            return (
              p[0] === b[0] && p[1] === b[1] && q[0] === a[0] && q[1] === a[1]
            )
          })
      )
      faces.push({
        a,
        b,
        h: modelled ? CUT - 0.01 : shared ? LOW : level.h,
        off: modelled ? 0.02 : shared ? 0.075 : 0.125,
      })
    })
    // The outside walls stand over the cut behind the rooms; before them, only their back is there.
    if (own && opened?.tops.length)
      for (const { a, b, out, inner } of opened.facades) {
        const at = middleOf(a, b)
        const near: Point = [at[0] - out[0] * 0.2, at[1] - out[1] * 0.2]
        if (inner || !inside(own.poly, near)) continue
        // The inside on its left.
        const left = (b[0] - a[0]) * out[1] - (b[1] - a[1]) * out[0] < 0
        const [from, to] = left ? [a, b] : [b, a]
        faces.push({ a: from, b: to, from: CUT, h: level.h, off: 0.02 })
      }
    this.rooms.set(
      r.id,
      this.lamplit(r.id, r, level.id, g, floor, r.poly, faces, modelled)
    )
  }

  /** A room and the halo of its lamps, on its floor and its walls. */
  private lamplit(
    id: string,
    room: PlanRoom | null,
    levelId: string | null,
    g: THREE.Group,
    floor: Painted,
    poly: Point[],
    faces: Lit[],
    modelled = false
  ): RoomRecord {
    const out = !room || !!room.out
    const lamps = lampUniforms(this.warm)
    if (out) lamps.cut.value = 12
    const b = boxOf(poly)!
    // The corners of a rectangular room get darker, where the light is not worked out.
    if (!out && poly.length === 4 && !this.p.style.still)
      if (
        poly.every(
          ([x, y]) => [b.x0, b.x1].includes(x) && [b.y0, b.y1].includes(y)
        )
      )
        lamps.box.value.set(b.x0, b.y0, b.x1, b.y1)

    const y = out ? STEP + 0.03 : 0.015
    const at: number[] = []
    const ground = this.flat(poly)
    const pos = ground.attributes.position
    for (const i of ground.index!.array) at.push(pos.getX(i), y, pos.getZ(i))
    ground.dispose()
    const onFloor = at.length / 3
    for (const f of faces) {
      const l = Math.hypot(f.b[0] - f.a[0], f.b[1] - f.a[1])
      const u = [(f.b[0] - f.a[0]) / l, (f.b[1] - f.a[1]) / l]
      const n = [-u[1] * f.off, u[0] * f.off]
      const [p, q] = [f.a, f.b].map((c) => [c[0] + n[0], c[1] + n[1]])
      // Seen from the inside only.
      const y0 = f.from ?? 0
      at.push(p[0], y0, p[1], q[0], y0, q[1], q[0], f.h, q[1])
      at.push(p[0], y0, p[1], q[0], f.h, q[1], p[0], f.h, p[1])
    }
    const geometry = new THREE.BufferGeometry()
    geometry.setAttribute("position", new THREE.Float32BufferAttribute(at, 3))
    // The floor of the real styles gets the light of the lamps by itself.
    if (this.p.style.lush && !modelled) geometry.setDrawRange(onFloor, Infinity)
    const halo = new THREE.Mesh(geometry, haloMaterial(lamps))
    halo.renderOrder = 2
    halo.raycast = () => {}
    g.add(halo)
    floor.material.userData.lamps = lamps
    if (room?.out && levelId) this.outside.push({ levelId, o: floor })
    const [mx, my] = middle(poly)
    return {
      id,
      room,
      levelId,
      g,
      floor,
      halo,
      lamps,
      at: new THREE.Vector3(mx, 0.2, my),
      stuff: [],
    }
  }

  /** Where the roof of a floor is put: it goes with the floor above. */
  private roof(levelId: string, over: LevelRecord) {
    const g = this.open(levelId, over)
    this.roofs.push({ levelId, g })
    return g
  }

  /** What the weather reaches, put with a floor. */
  private open(levelId: string, over: LevelRecord) {
    const g = new THREE.Group()
    over.g.add(g)
    this.outside.push({ levelId, o: g })
    return g
  }

  private garden(
    levelId: string,
    { low, tall: high, patch: filled }: Surroundings,
    on: LevelRecord,
    buildingId: string,
    G: THREE.Group,
    home: Box
  ) {
    const g = new THREE.Group()
    const tall = new THREE.Group()
    const patch = new THREE.Group()
    g.position.y = on.z
    G.add(g)
    g.add(tall, patch)
    const put = (into: THREE.Group, pieces: ModelPiece[]) => {
      for (const { geometry, color, map, opacity } of pieces) {
        const m = new THREE.Mesh(geometry, this.p.imported(color, map, opacity))
        m.castShadow = opacity > 0.6
        m.receiveShadow = true
        m.raycast = () => {}
        into.add(m)
      }
    }
    put(g, low)
    put(tall, high)
    put(patch, filled)
    const { min, max } = new THREE.Box3().setFromObject(g)
    const size = (max.x - min.x) * (max.z - min.z)
    const ground = size > 2 * (home.x1 - home.x0) * (home.y1 - home.y0)
    this.gardens.push({ levelId, buildingId, g, tall, patch, ground })
    this.outside.push({ levelId, o: g })
  }

  /** An imported floor, as its file draws it. */
  private model(
    level: PlanLevel,
    pieces: ModelPiece[],
    opened: Cutaway,
    on: LevelRecord,
    over: LevelRecord
  ) {
    const cut = new THREE.Plane(new THREE.Vector3(0, -1, 0), 1e4)
    const above = new THREE.Plane(new THREE.Vector3(0, 1, 0), 1e4)
    const own = new THREE.Group()
    const roof = this.roof(level.id, over)
    roof.position.y = on.z - over.z
    on.g.add(own)
    const { open, plain } = this.fill(level, own, cut)
    this.tops(level, opened, own, { open, plain }, above)
    const fixed = [opened.fixed.low, ...opened.fixed.tall].map((piece) => {
      const g = new THREE.Group()
      for (const { geometry, color, map, opacity } of piece) {
        const m = new THREE.Mesh(geometry, this.p.imported(color, map, opacity))
        m.castShadow = opacity > 0.6
        m.receiveShadow = true
        m.raycast = () => {}
        g.add(m)
      }
      own.add(g)
      return g
    })
    for (const {
      layer,
      geometry,
      color,
      map,
      opacity,
      solid,
      plug,
    } of pieces) {
      // The plan says where each one is.
      if (layer === "piece" || layer === "land") continue
      // Put piece by piece.
      if (layer === "furniture") continue
      const m: Painted = new THREE.Mesh(
        geometry,
        this.p.imported(color, map, opacity)
      )
      if (layer === "shell") {
        m.material.clippingPlanes = [cut]
        m.material.clipShadows = true
        m.userData.cut = cut
        if (solid && opacity > 0.6 && !this.p.style.wire) {
          m.material.side = THREE.FrontSide
          m.material.shadowSide = THREE.DoubleSide
          ;(plug ? plain : own).add(this.section(geometry, cut))
        }
      }
      m.castShadow = opacity > 0.6
      m.receiveShadow = true
      m.raycast = () => {}
      ;(plug ? plain : layer === "roof" ? roof : own).add(m)
    }
    this.models.push({
      levelId: level.id,
      groups: [own, roof],
      cut,
      over: above,
      stands: opened.tops.length > 0,
    })
    this.goDown(level, own, opened, fixed)
  }

  /** The outside walls of an imported floor over its cut: whole, or as a veil before the rooms. */
  private tops(
    level: PlanLevel,
    { tops }: Cutaway,
    own: THREE.Group,
    { open, plain }: { open: THREE.Group; plain: THREE.Group },
    over: THREE.Plane
  ) {
    const add = (
      to: THREE.Group,
      out: Point,
      as: CutawayRecord["as"],
      meshes: THREE.Mesh[],
      plug = false
    ) => {
      if (!meshes.length) return
      const o = new THREE.Group()
      for (const m of meshes) m.raycast = () => {}
      o.add(...meshes)
      to.add(o)
      this.cutaways.push({
        levelId: level.id,
        o,
        out: new THREE.Vector3(out[0], 0, out[1]),
        as,
        plug,
      })
    }
    const whole = (p: Part) => {
      const geometry = geometryOf(p)
      const m: Painted = new THREE.Mesh(
        geometry,
        this.p.imported(p.color, p.map, p.opacity)
      )
      m.castShadow = p.opacity > 0.6
      m.receiveShadow = true
      m.userData.over = over
      if (!p.solid || p.opacity <= 0.6 || this.p.style.wire) return [m]
      m.material.side = THREE.FrontSide
      m.material.shadowSide = THREE.DoubleSide
      return [m, this.section(geometry)]
    }
    const veil = (p: Part | null, opacity: number, color = WALL) => {
      if (!p) return []
      const m = new THREE.Mesh(
        geometryOf(p),
        this.p.imported(color, null, opacity)
      )
      m.material.depthWrite = false
      m.renderOrder = 3
      return [m]
    }
    for (const { out, parts, plugs, veil: v, fittings } of tops) {
      add(own, out, "up", parts.flatMap(whole))
      add(plain, out, "up", plugs.flatMap(whole), true)
      add(own, out, "down", [...veil(v.face, VEIL), ...veil(v.edge, EDGE)])
      add(
        open,
        out,
        "down",
        fittings.flatMap((p) => veil(p, p.opacity, p.color))
      )
    }
  }

  /** The furniture taller than the cut of its floor goes down with the walls, unless the one it is
   * against stands. */
  private goDown(
    level: PlanLevel,
    g: THREE.Object3D,
    { facades, fixed }: Cutaway,
    [, ...tall]: THREE.Group[]
  ) {
    const items = [...this.items.values()].filter(
      (i) => i.levelId === level.id && !i.garden
    )
    const all = [...tall, ...items.map((i) => i.o)]
    g.updateWorldMatrix(true, false)
    const into = new THREE.Matrix4().copy(g.matrixWorld).invert()
    const blocks = all.map((o) => this.boundsOf(o).applyMatrix4(into))
    const placed = [...blocks, ...fixed.blocks].map(({ min, max }) => ({
      min,
      max,
      outdoors: !!roomAt(level, [(min.x + max.x) / 2, (min.z + max.z) / 2])
        ?.out,
    }))
    descents(placed, facades, level.h).forEach((d, i) => {
      if (d && all[i]) this.goesDown(level.id, all[i], into, d)
    })
  }

  private goesDown(
    levelId: string,
    o: THREE.Group,
    into: THREE.Matrix4,
    { out: wall, gone }: Descent
  ) {
    const whole = new THREE.Group()
    whole.add(...o.children)
    const low = new THREE.Group()
    const p = new THREE.Vector3()
    o.add(whole, low)
    whole.traverse((x) => {
      const m = x as Painted
      if (!m.isMesh || gone) return
      const to = into.clone().multiply(m.matrixWorld)
      const back = to.clone().invert()
      const geometry = m.geometry.clone()
      const at = geometry.attributes.position
      const put = new Float32Array(at.count * 3)
      for (let i = 0; i < at.count; i++) {
        p.fromBufferAttribute(at, i).applyMatrix4(to)
        p.y = lowered(p.y)
        p.applyMatrix4(back).toArray(put, 3 * i)
      }
      geometry.setAttribute("position", new THREE.BufferAttribute(put, 3))
      const n = new THREE.Mesh(geometry, m.material)
      n.applyMatrix4(
        new THREE.Matrix4().copy(o.matrixWorld).invert().multiply(m.matrixWorld)
      )
      n.castShadow = m.castShadow
      n.receiveShadow = m.receiveShadow
      n.renderOrder = m.renderOrder
      n.raycast = m.raycast
      low.add(n)
    })
    const out = wall ? new THREE.Vector3(wall[0], 0, wall[1]) : undefined
    this.cutaways.push({ levelId, o: whole, out, as: "whole" })
    if (!gone) this.cutaways.push({ levelId, o: low, out, as: "down" })
    // The pointer does not see what is hidden.
    for (const group of [whole, low])
      group.traverse((x) => {
        const m = x as THREE.Mesh
        if (!m.isMesh) return
        const ray = m.raycast
        m.raycast = function (caster, hits) {
          if (group.visible) ray.call(this, caster, hits)
        }
      })
  }

  /** What closes the openings of an imported floor over its cut. */
  private fills(level: PlanLevel): Part[] {
    return this.filling(level).flatMap(([size, [x, y, z]]) => {
      const m = new THREE.BoxGeometry(...size)
        .toNonIndexed()
        .translate(x, y + size[1] / 2, z)
      return [
        {
          color: WALL,
          opacity: 1,
          map: null,
          uv: null,
          position: m.attributes.position.array as Float32Array,
          normal: m.attributes.normal.array as Float32Array,
        },
      ]
    })
  }

  private filling(level: PlanLevel): [Triple, Triple][] {
    // Those of the walls drawn again come with them.
    return (level.built?.openings ?? level.openings).flatMap(
      (o): [Triple, Triple][] => {
        if (o.kind === "gap" || o.off === undefined) return []
        if (level.built && !holds(level, o)) return []
        const [x, y] = openingMiddle(o)
        const [sill, top] = openingHeights(o)
        const across = o.axis === "x"
        // Over its frame too.
        const [w, h] = [o.w + 0.04, top - sill + 0.14]
        return [
          [
            across ? [w, h, 0.16] : [0.16, h, w],
            [x + (across ? 0 : o.off), sill - 0.07, y + (across ? o.off : 0)],
          ],
        ]
      }
    )
  }

  /** What closes the windows of an imported floor when they are hidden. */
  private fill(level: PlanLevel, own: THREE.Group, cut: THREE.Plane) {
    const [open, plain] = [new THREE.Group(), new THREE.Group()]
    own.add(open, plain)
    for (const [size, at] of this.filling(level)) {
      const m = this.p.box(plain, size, at, WALL)
      m.material.clippingPlanes = [cut]
      m.material.clipShadows = true
      m.userData.cut = cut
      m.raycast = () => {}
    }
    this.holes.push({ levelId: level.id, open, plain })
    return { open, plain }
  }

  /** The inside of the walls, only seen where they are cut: one flat colour makes them full. */
  private section(geometry: THREE.BufferGeometry, cut?: THREE.Plane) {
    const m = new THREE.Mesh(
      geometry,
      new THREE.MeshBasicMaterial({
        color: SECTION,
        side: THREE.BackSide,
        clippingPlanes: cut ? [cut] : null,
        // Walls that touch share a face: the inside of one wins over the outside of the other.
        // No slope factor, it would go through thin floors.
        polygonOffset: true,
        polygonOffsetUnits: -4,
      })
    )
    m.raycast = () => {}
    return m
  }

  private wall(g: THREE.Group, level: PlanLevel, run: WallRun) {
    const { a, b, out } = run
    const length = Math.hypot(b[0] - a[0], b[1] - a[1])
    if (length < 0.02) return
    const u: Point = [(b[0] - a[0]) / length, (b[1] - a[1]) / length]
    const frame = () => {
      const o = new THREE.Group()
      o.position.set(a[0], 0, a[1])
      o.rotation.y = -Math.atan2(u[1], u[0])
      return o
    }
    const full = frame()
    const open = new THREE.Group()
    full.add(open)
    g.add(full)
    const T = out ? 0.22 : 0.12
    const H = out ? level.h : LOW
    const over = out ? 0.11 : 0
    const start = -over
    const end = length + over
    const part = (
      to: THREE.Group,
      from: number,
      till: number,
      y0: number,
      y1: number,
      color: string,
      options?: THREE.MeshStandardMaterialParameters,
      thick = T
    ) =>
      till - from < 0.02 || y1 - y0 < 0.02
        ? null
        : this.p.box(
            to,
            [till - from, y1 - y0, thick],
            [(from + till) / 2, y0, 0],
            color,
            options
          )
    const zero = run.ax === null ? 0 : a[run.ax]
    const holes = run.openings.map((o) => ({
      o,
      from: Math.max(0, o.from - zero),
      till: Math.min(length, o.from - zero + o.w),
    }))
    if (this.p.style.still)
      this.block(g, frame(), level, holes, start, end, out)

    let at = start
    for (const { o, from, till } of holes) {
      part(open, at, from, 0, H, WALL)
      at = till
      if (o.kind === "window") {
        const [sill, top] = openingHeights(o)
        part(open, from, till, 0, sill, WALL)
        part(open, from, till, top, H, WALL)
        const pane = part(
          open,
          from,
          till,
          sill,
          top,
          "#9fd0ff",
          { transparent: true, opacity: 0.22, roughness: 0.1 },
          T * 0.15
        )
        if (pane) pane.castShadow = false
        if (this.p.fine) this.sash(open, from, till, sill, top, T / 2, part)
        continue
      }
      if (out) part(open, from, till, 2.1, H, WALL)
      if (o.kind === "gate") {
        // A sectional door, pulled half up.
        if (out) part(open, from, till, 1.5, 2.1, "#cfd6ea", {}, 0.06)
        continue
      }
      const tall = out ? 2.05 : 1
      const leaf = out ? "#4f6fae" : "#c3a27c"
      if (o.slide) {
        const seen = (till - from) * SLID
        const [l0, l1] = o.hinge ? [till - seen, till] : [from, from + seen]
        part(open, l0, l1, 0, tall, leaf, {}, 0.04)
        continue
      }
      // Ajar, towards the back or the left unless told otherwise (as drawn on the plan).
      const side = (run.ax ? 1 : -1) * (o.flip ? -1 : 1)
      this.p.box(
        open,
        [0.05, tall, o.w * 0.9],
        [o.hinge ? till : from, 0, side * o.w * 0.45],
        leaf
      )
    }
    part(open, at, end, 0, H, WALL)
    if (holes.length) {
      const plain = new THREE.Group()
      full.add(plain)
      part(plain, start, end, 0, H, WALL)
      this.holes.push({ levelId: level.id, open, plain })
    }
    if (!out) return
    // The floor goes under the wall.
    const base = frame()
    g.add(base)
    part(base, start, end, -0.19, -0.01, SLAB)
    const foot = frame()
    foot.visible = false
    g.add(foot)
    at = start
    for (const { from, till } of [...holes, { from: end, till: end }]) {
      part(foot, at, from, 0, 0.22, "#b9c2dc")
      at = till
    }
    this.walls.push({
      levelId: level.id,
      full,
      foot,
      out: new THREE.Vector3(out[0], 0, out[1]),
    })
  }

  private sash(
    open: THREE.Group,
    from: number,
    till: number,
    sill: number,
    top: number,
    thick: number,
    part: (
      to: THREE.Group,
      from: number,
      till: number,
      y0: number,
      y1: number,
      color: string,
      options?: THREE.MeshStandardMaterialParameters,
      thick?: number
    ) => unknown
  ) {
    const bar = (a: number, b: number, y0: number, y1: number) =>
      part(open, a, b, y0, y1, "#3c4568", {}, thick)
    bar(from, from + 0.05, sill, top)
    bar(till - 0.05, till, sill, top)
    bar(from, till, sill, sill + 0.05)
    bar(from, till, top - 0.05, top)
    const m = (from + till) / 2
    if (till - from > 1.5) bar(m - 0.025, m + 0.025, sill, top)
  }

  /** The walls at their full height, for the light of the lamps only. */
  private block(
    g: THREE.Group,
    o: THREE.Group,
    level: PlanLevel,
    holes: { o: PlanLevel["openings"][number]; from: number; till: number }[],
    start: number,
    end: number,
    out: Point | null
  ) {
    g.add(o)
    this.blocker ??= new THREE.MeshBasicMaterial({
      colorWrite: false,
      depthWrite: false,
    })
    this.blocker.userData.shared = true
    const add = (
      from: number,
      till: number,
      y0: number,
      y1: number,
      plain = false
    ) => {
      if (till - from < 0.02 || y1 - y0 < 0.02) return
      const mesh = new THREE.Mesh(
        new THREE.BoxGeometry(till - from, y1 - y0, out ? 0.1 : 0.05),
        this.blocker
      )
      mesh.position.set((from + till) / 2, (y0 + y1) / 2, 0)
      mesh.castShadow = true
      mesh.visible = false
      mesh.raycast = () => {}
      o.add(mesh)
      this.blockers.push({ levelId: level.id, mesh, plain })
    }
    let at = Math.min(start, -0.11)
    for (const h of holes) {
      add(at, h.from, 0, level.h)
      const [sill, top] = openingHeights(h.o)
      add(h.from, h.till, 0, sill)
      add(h.from, h.till, Math.min(top, 2.1), level.h)
      add(h.from, h.till, 0, level.h, true)
      at = h.till
    }
    add(at, Math.max(end, end + 0.11), 0, level.h)
  }

  // ---------- What covers a floor ----------

  private flatRoof(g: THREE.Group, boxes: Box[], y: number) {
    for (const b of boxes) {
      const at = (w: number): [number, number] => [
        b.x1 - b.x0 + w,
        b.y1 - b.y0 + w,
      ]
      const [x, z] = [(b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2]
      const [w, d] = at(0.5)
      this.p.box(g, [w, 0.14, d], [x, y, z], "#46527c")
    }
  }

  private terrace(g: THREE.Group, boxes: Box[], house: Point[][], y: number) {
    const top = Math.max(y + 0.16, -0.04)
    for (const b of boxes) {
      const [w, d] = [b.x1 - b.x0, b.y1 - b.y0]
      const [x, z] = [(b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2]
      this.p.box(g, [w + 0.22, top - y - 0.03, d + 0.22], [x, y, z], SLAB)
      this.p.box(g, [w, 0.03, d], [x, top - 0.03, z], FLOOR.deck)
    }
    for (const { a, b } of railsOf(boxes, house)) {
      const l = Math.hypot(b[0] - a[0], b[1] - a[1])
      const o = new THREE.Group()
      o.position.set(a[0], top, a[1])
      o.rotation.y = -Math.atan2(b[1] - a[1], b[0] - a[0])
      g.add(o)
      for (const h of [0.45, 0.95])
        this.p.box(o, [l, 0.04, 0.04], [l / 2, h, 0], RAIL)
      const posts = Math.max(1, Math.round(l / 0.8))
      for (let i = 0; i <= posts; i++)
        this.p.box(o, [0.04, 0.97, 0.04], [(i * l) / posts, 0, 0], RAIL)
    }
  }

  /** Two slopes along the longest side, closed at both ends. */
  private gableRoof(g: THREE.Group, box: Box): THREE.Object3D[] {
    const [w, d] = [box.x1 - box.x0, box.y1 - box.y0]
    const o = new THREE.Group()
    o.position.set((box.x0 + box.x1) / 2, 0, (box.y0 + box.y1) / 2)
    if (d > w) o.rotation.y = Math.PI / 2
    g.add(o)
    const [long, half] = [Math.max(w, d), Math.min(w, d) / 2]
    const slope = 0.4
    const rise = half * Math.tan(slope)
    for (const s of [-1, 1]) {
      const side = new THREE.Group()
      side.position.y = rise + 0.06
      side.rotation.x = s * slope
      o.add(side)
      const deep = half / Math.cos(slope) + 0.4
      this.p.box(
        side,
        [long + 1, 0.14, deep],
        [0, -0.12, (s * deep) / 2],
        "#46527c"
      )
    }
    return [-1, 1].map((s) => {
      const shape = new THREE.Shape([
        new THREE.Vector2(-half - 0.1, -0.02),
        new THREE.Vector2(half + 0.1, -0.02),
        new THREE.Vector2(0, rise),
      ])
      const m: Painted = new THREE.Mesh(
        new THREE.ShapeGeometry(shape),
        this.p.material(WALL, { side: THREE.DoubleSide })
      )
      m.rotation.y = Math.PI / 2
      m.position.x = (s * long) / 2
      o.add(m)
      return m
    })
  }

  // ---------- The furniture ----------

  private furnish(item: PlanItem, level: PlanLevel | null, g: THREE.Group) {
    const piece = isPiece(item.kind)
    const o = piece
      ? this.imported(item.kind, level?.model)
      : buildFurniture(this.p, item.kind)
    const room = level && roomAt(level, [item.x, item.y])
    const indoors = !!room && !room.out
    this.pose(o, item, indoors)
    g.add(o)
    const record: ItemRecord = {
      item,
      levelId: level?.id ?? null,
      o,
      g,
      roomId: room?.id ?? (level ? "" : "site"),
      garden: piece && !!this.partsOf(item.kind, level?.model)[0]?.piece?.land,
      low: piece && this.size(item.kind, level?.model).max.y <= LYING,
    }
    this.items.set(item.id, record)
    const lit = this.rooms.get(record.roomId)
    if (lit)
      o.traverse((x) => {
        const m = x as Painted
        if (m.isMesh && m.material.userData.drawn) lit.stuff.push(m)
      })
    const { lush, still } = this.p.style
    if (piece || !indoors || !lush || still || FLAT.has(item.kind)) return
    // A soft shadow where it touches the floor.
    const b = this.size(item.kind)
    if (b.isEmpty()) return
    const spot = new THREE.Mesh(
      new THREE.PlaneGeometry(
        (b.max.x - b.min.x) * 1.35 + 0.15,
        (b.max.z - b.min.z) * 1.35 + 0.15
      ),
      new THREE.MeshBasicMaterial({
        color: "#120c08",
        map: this.p.dot(),
        transparent: true,
        opacity: 0.55,
        depthWrite: false,
      })
    )
    spot.rotation.x = -Math.PI / 2
    spot.position.set((b.min.x + b.max.x) / 2, 0.024, (b.min.z + b.max.z) / 2)
    spot.renderOrder = 1
    spot.raycast = () => {}
    o.add(spot)
  }

  /** What a piece of furniture spans in the home. `shown`: as it is now, once gone down too. */
  boundsOf(o: THREE.Object3D, shown = false) {
    const box = new THREE.Box3()
    o.updateWorldMatrix(true, true)
    const add = (x: THREE.Object3D) => {
      const m = x as THREE.Mesh
      if (m.isMesh && m.castShadow) box.expandByObject(m)
    }
    if (shown) o.traverseVisible(add)
    else o.traverse(add)
    return box.isEmpty() ? new THREE.Box3().setFromObject(o) : box
  }

  /** The light of a lamp of the furniture: under one that hangs, else at its top, as one that
   * lights up. */
  lampOf({ o, g, item }: ItemRecord, live: LiveLook): Lamp {
    const box = this.boundsOf(o)
    const at = g.worldToLocal(box.getCenter(new THREE.Vector3()))
    const low = g.worldToLocal(box.min.clone()).y
    const high = g.worldToLocal(box.max.clone()).y
    const way = itemAims.find((a) => a.id === item.aim)?.ways[0]
    at.y = low > 1 && item.aim !== "up" ? low - 0.05 : high + 0.05
    // A long one shines along its length.
    const { x, z } = box.getSize(new THREE.Vector3())
    const length = Math.max(x, z) > 0.8 ? 0.9 : 0
    return {
      at,
      color: new THREE.Color(live.color).multiplyScalar(
        (live.bright / 100) * 1.5
      ),
      length,
      ...(way && { dir: new THREE.Vector3(...way) }),
    }
  }

  /** A piece of furniture that is a lamp shines. */
  showLight({ o, item }: ItemRecord, live: LiveLook | undefined) {
    if (item.device_id === undefined || live?.family !== "light") return
    o.traverse((x) => {
      const m = x as Painted
      if (!m.isMesh || !("emissive" in m.material)) return
      m.material.emissive.set(live.on ? live.color : "#000000")
      m.material.emissiveIntensity = live.on ? 0.3 + live.bright / 200 : 0
    })
  }

  /** On the ground around a car: what its charger does. */
  showCharge(r: ItemRecord, color: string | undefined) {
    if (!color) {
      if (r.charge) r.charge.visible = false
      return
    }
    if (!r.charge) {
      const b = this.size(
        r.item.kind,
        this.levels.get(r.levelId ?? "")?.level?.model
      )
      if (b.isEmpty()) return
      r.charge = new THREE.Mesh(
        new THREE.PlaneGeometry(
          (b.max.x - b.min.x) * 2.6 + 0.4,
          (b.max.z - b.min.z) * 1.8 + 0.4
        ),
        new THREE.MeshBasicMaterial({
          map: this.p.dot(),
          transparent: true,
          depthWrite: false,
        })
      )
      r.charge.rotation.x = -Math.PI / 2
      r.charge.position.set(
        (b.min.x + b.max.x) / 2,
        b.min.y + 0.03,
        (b.min.z + b.max.z) / 2
      )
      r.charge.renderOrder = 2
      r.charge.raycast = () => {}
      r.o.add(r.charge)
    }
    r.charge.visible = true
    r.charge.material.color.set(color)
  }

  pose(o: THREE.Object3D, item: PlanItem, indoors: boolean) {
    o.position.set(item.x, indoors || isPiece(item.kind) ? 0 : STEP, item.y)
    o.rotation.y = (-item.rot * Math.PI) / 180
    if (item.scale) o.scale.set(...item.scale)
  }

  /** What a piece of furniture covers around its place, once turned. */
  footprint(item: PlanItem, model?: string): Point[] {
    const b = this.size(item.kind, model)
    const [sx, , sz] = item.scale ?? [1, 1, 1]
    const a = (item.rot * Math.PI) / 180
    if (b.isEmpty()) return rectangle(-0.3, -0.3, 0.3, 0.3)
    return rectangle(b.min.x, b.min.z, b.max.x, b.max.z).map(([x, z]) => [
      x * sx * Math.cos(a) - z * sz * Math.sin(a),
      x * sx * Math.sin(a) + z * sz * Math.cos(a),
    ])
  }

  /** The piece of furniture between the walls of its room. */
  hold(item: PlanItem, level: PlanLevel | null): PlanItem {
    const room = level && roomAt(level, [item.x, item.y])
    if (level ? !room || room.out : !this.site) return item
    const box = room
      ? boxOf(room.poly)!
      : { x0: 0, y0: 0, x1: this.site!.w, y1: this.site!.d }
    const f = boxOf(this.footprint(item, level?.model))!
    const keep = (v: number, lo: number, hi: number) =>
      lo > hi ? v : Math.round(Math.max(lo, Math.min(hi, v)) * 100) / 100
    const at = {
      ...item,
      x: keep(item.x, box.x0 + 0.12 - f.x0, box.x1 - 0.12 - f.x1),
      y: keep(item.y, box.y0 + 0.12 - f.y0, box.y1 - 0.12 - f.y1),
    }
    return !room || inside(room.poly, [at.x, at.y]) ? at : item
  }
}
