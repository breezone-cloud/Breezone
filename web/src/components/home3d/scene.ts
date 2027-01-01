import * as THREE from "three"
import { OrbitControls } from "three/addons/controls/OrbitControls.js"
import {
  againstWall,
  buildingCentre,
  inside,
  levelBox,
  levelOf,
  nearestInside,
  nearestOpening,
  openingHeights,
  openingMiddle,
  round,
  roomAt,
  stand,
  turn,
  type HomePlan,
  type PlacedDevice,
  type PlanBuilding,
  type PlanItem,
  type Point,
} from "@/lib/home-plan"
import { type EnergyLayout, type HomeEnergy } from "@/lib/home-energy"
import { EnergyLines, RoomHeat } from "./energy-lines"
import { House, type LevelRecord, type RoomRecord } from "./house"
import { CUT } from "@/lib/model-cutaway"
import { aimOf, CHARGE, type LiveLook } from "./looks"
import {
  buildDevice,
  showState,
  type DeviceModel,
  type Lamp,
  type ShutterFrame,
} from "./models"
import { LAMPS, Paint, remove } from "./paint"
import { DIM, Sky, sunBeside, sunFrom, wet, type SkyState } from "./sky"
import { SoftLight, type LitLamp, type Shot } from "./soft-light"
import type { Style } from "./styles"

/** "site", the id of a building, or that of a floor. */
export type ViewId = string

export type SceneOptions = {
  view: ViewId
  night: boolean
  /** The doors and the windows show. */
  openings: boolean
  /** The roofs show; they do unless told. */
  roofs?: boolean
  /** The floors of a building stay one on the other. */
  together?: boolean
  /** From above. */
  top?: boolean
  /** What is moved by dragging it. */
  edit?: "buildings" | "furniture" | "devices" | "models"
  /** The floors whose 3D model is moved, their ids one after the other ("models"). */
  moving?: string
  /** What is framed: a building, a piece of furniture, a device. */
  selected?: string | number | null
  zoom?: number
  /** The energy of the home, instead of its devices. */
  energy?: EnergyShown | null
  /** The weather of now; none: the light of the style. */
  sky?: SkyState | null
}

export type EnergyShown = { now: HomeEnergy; layout: EnergyLayout | null }

export type SceneEvents = {
  onBuilding?: (id: string | null) => void
  onRoom?: (id: string) => void
  onDevice?: (id: number) => void
  onItem?: (id: string | null) => void
  /** Let go at a new place. */
  onBuildingMoved?: (b: PlanBuilding) => void
  onItemMoved?: (item: PlanItem) => void
  onDeviceMoved?: (d: PlacedDevice) => void
  /** How far the models went. */
  onModelsMoved?: (x: number, y: number) => void
}

/** A place aimed at: on a floor, or on the land. */
export type Spot = { level?: string; x: number; y: number }

type DeviceRecord = {
  placed: PlacedDevice
  model: DeviceModel
  live: LiveLook
  room: RoomRecord | null
  g: THREE.Group
  hit: THREE.Mesh
}

type Held =
  | { kind: "building"; b: PlanBuilding; dx: number; dy: number; spin: boolean }
  /** `h`: the height it was taken by. */
  | { kind: "item"; item: PlanItem; dx: number; dy: number; h: number }
  | { kind: "device"; placed: PlacedDevice }
  | { kind: "models"; from: Point; by: Point }

const ACCENT = "#5fd0c3"
/** The colour of a low sun. */
const EVENING = new THREE.Color("#ff9a4d")
const UP = new THREE.Vector3(0, 1, 0)
/** What hangs on a wall turns its back to it when it comes near. */
const ON_WALL = new Set<LiveLook["look"]>([
  "ac",
  "ac_vent",
  "wall_lamp",
  "radiator",
  "towel_rail",
  "thermostat",
  "tv",
  "camera",
  "charger",
  "sensor",
  "plug",
  "cabinet",
  "strip",
])
/** Neither it nor what holds it is hidden. */
const shows = (o: THREE.Object3D | null): boolean =>
  !o || (o.visible && shows(o.parent))
const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches

/** The home in 3D, in an element: what the plan and the devices say, seen from a point. */
export class HomeScene {
  private readonly el: HTMLElement
  private readonly style: Style
  private readonly events: SceneEvents
  private readonly r: THREE.WebGLRenderer
  private readonly scene = new THREE.Scene()
  private readonly camera = new THREE.PerspectiveCamera(32, 1, 0.1, 400)
  private readonly orbit: OrbitControls
  private readonly sky = new THREE.HemisphereLight()
  private readonly sun = new THREE.DirectionalLight()
  private readonly paint: Paint
  private readonly house: House
  private readonly soft: SoftLight | null
  private readonly devices = new Map<number, DeviceRecord>()
  private readonly tags = new Map<string, HTMLElement>()
  private readonly ray = new THREE.Raycaster()
  private readonly watch: ResizeObserver
  private readonly ink?: THREE.LineBasicMaterial
  private readonly outline?: THREE.MeshBasicMaterial
  private plan: HomePlan | null = null
  private o: SceneOptions = { view: "site", night: false, openings: true }
  private readonly heat = new RoomHeat()
  private readonly weather: Sky
  private energy: EnergyLines | null = null
  private lamps: LitLamp[] = []
  private live: ReadonlyMap<number, LiveLook> = new Map()
  private mark: THREE.Object3D | null = null
  private knob: THREE.Mesh | null = null
  private held: Held | null = null
  private down: Point | null = null
  private frame: { at: THREE.Vector3; r: number; polar: number } | null = null
  private framed = ""
  /** The user turned the view: a new size of the page leaves it as it is. */
  private turned = false
  private raf = 0
  private sliding = 0
  private gone = false

  constructor(el: HTMLElement, style: Style, events: SceneEvents = {}) {
    this.el = el
    this.style = style
    this.events = events
    this.r = new THREE.WebGLRenderer({
      antialias: true,
      alpha: true,
      preserveDrawingBuffer: true,
    })
    this.r.setPixelRatio(Math.min(devicePixelRatio, 2))
    this.r.shadowMap.enabled = true
    this.r.localClippingEnabled = true
    this.r.shadowMap.type = THREE.PCFShadowMap
    this.r.toneMapping = style.flat
      ? THREE.NoToneMapping
      : THREE.ACESFilmicToneMapping
    const canvas = this.r.domElement
    canvas.className = "absolute inset-0 size-full touch-none outline-none"
    el.prepend(canvas)

    this.orbit = new OrbitControls(this.camera, canvas)
    this.orbit.maxPolarAngle = 1.45
    this.orbit.enableDamping = false
    this.orbit.minDistance = 2
    this.orbit.maxDistance = 250
    this.orbit.addEventListener("start", () => (this.turned = true))
    this.orbit.addEventListener("change", () => {
      this.followEye()
      this.soft?.restart(false)
      this.next()
    })

    this.sun.castShadow = true
    this.sun.shadow.mapSize.set(2048, 2048)
    this.sun.shadow.bias = -0.0006
    this.sun.shadow.normalBias = 0.03
    this.scene.add(this.sky, this.sun, this.sun.target)
    this.camera.layers.enable(1)
    this.ray.layers.enable(1)

    this.paint = new Paint(style)
    this.house = new House(this.scene, this.paint)
    this.weather = new Sky(this.scene, this.paint)
    this.soft = style.still
      ? new SoftLight(this.r, this.scene, style.still)
      : null
    if (style.wire) {
      this.ink = new THREE.LineBasicMaterial()
      this.ink.userData.shared = true
    }
    if (style.id === "drawing") this.outline = this.outlineMaterial()
    this.reflect()

    canvas.addEventListener("pointerdown", this.onDown)
    canvas.addEventListener("pointermove", this.onMove)
    canvas.addEventListener("pointerup", this.onUp)
    canvas.addEventListener("pointercancel", this.onCancel)
    document.addEventListener("visibilitychange", this.onVisible)
    this.watch = new ResizeObserver(() => this.resize())
    this.watch.observe(el)
    this.resize()
  }

  dispose() {
    this.gone = true
    cancelAnimationFrame(this.raf)
    cancelAnimationFrame(this.sliding)
    this.watch.disconnect()
    document.removeEventListener("visibilitychange", this.onVisible)
    this.orbit.dispose()
    for (const d of this.devices.values()) remove(d.model.o)
    this.heat.dispose()
    this.energy?.dispose()
    this.weather.dispose()
    this.house.dispose()
    this.soft?.dispose()
    this.paint.dispose()
    this.ink?.dispose()
    this.outline?.dispose()
    this.scene.environment?.dispose()
    this.r.dispose()
    this.r.forceContextLoss()
    this.r.domElement.remove()
  }

  /** Shows this plan, with its devices as they are now. */
  update(
    plan: HomePlan,
    live: ReadonlyMap<number, LiveLook>,
    options: SceneOptions
  ) {
    // Being dragged: the place let go will come with the next plan.
    const old = this.o
    this.plan = plan
    this.o = options
    this.live = live
    const land = this.house.setSite(plan.site)
    const built = this.house.setBuildings(plan.buildings)
    const placed = this.setDevices(plan.devices, live, built, land)
    const powered = this.showEnergy(old, built.size > 0 || land)
    const fresh = land || built.size > 0 || placed || powered
    if (fresh) this.dress()
    this.shine()
    const other =
      old.night !== options.night ||
      old.sky !== options.sky ||
      old.view !== options.view
    this.showOpenings()
    this.show()
    if (fresh || other || !this.lit) this.light(old)
    this.draw()
  }

  /** The lines of the energy on the land, and what the rooms use. Whether something was built. */
  private showEnergy(old: SceneOptions, rebuilt: boolean) {
    const now = this.o.energy
    const layout = (this.o.view === "site" && now?.layout) || null
    const land = this.house.land?.g
    let built = false
    if (this.energy && (layout !== this.energy.layout || rebuilt)) {
      this.energy.dispose()
      this.energy = null
    }
    if (layout && land && !this.energy) {
      this.energy = new EnergyLines(this.paint, layout)
      land.add(this.energy.g)
      built = true
    }
    if (now) this.energy?.set(now.now)
    if (rebuilt || old.energy?.now !== now?.now)
      this.heat.show(this.house.rooms, now?.now.rooms ?? new Map())
    return built
  }

  // ---------- The labels, drawn by the page ----------

  /** The element of a label, kept over what it names: `room:<id>`, `building:<id>`, `device:<id>`,
   * `item:<id>`, `energy:<flow>`, `site:w`, `site:d`, and `north`, which turns. */
  tag(key: string, el: HTMLElement | null) {
    if (el) this.tags.set(key, el)
    else this.tags.delete(key)
    this.next()
  }

  private anchor(key: string): THREE.Vector3 | null {
    const [kind, id] = [
      key.slice(0, key.indexOf(":")),
      key.slice(key.indexOf(":") + 1),
    ]
    if (kind === "room") {
      const r = this.house.rooms.get(id)
      return r ? r.g.localToWorld(r.at.clone()) : null
    }
    if (kind === "building") {
      const b = this.house.buildings.get(id)
      if (!b) return null
      const { x0, x1, y0, y1 } = b.box
      return b.G.localToWorld(
        new THREE.Vector3((x0 + x1) / 2, b.high + 1.1, (y0 + y1) / 2)
      )
    }
    if (kind === "device") {
      const d = this.devices.get(Number(id))
      const at = d?.model.o.getWorldPosition(new THREE.Vector3())
      if (at) at.y += d!.live.look === "shutter" ? 1.2 : 0.3
      return at ?? null
    }
    if (kind === "item") {
      const o = this.house.items.get(id)?.o
      if (!o) return null
      const box = this.house.boundsOf(o, true)
      const at = box.getCenter(new THREE.Vector3())
      return at.setY(box.max.y + 0.25)
    }
    const land = this.house.land
    if (kind === "energy") {
      const at = this.o.energy?.layout?.labels[id as "meter"]
      return at && land ? land.g.localToWorld(new THREE.Vector3(...at)) : null
    }
    const site = this.plan?.site
    if (kind !== "site" || !land || !site) return null
    return land.g.localToWorld(
      id === "w"
        ? new THREE.Vector3(site.w / 2, 0, site.d + 1.2)
        : new THREE.Vector3(site.w + 1.4, 0, site.d / 2)
    )
  }

  private place() {
    const w = this.el.clientWidth
    const h = this.el.clientHeight
    const put = (el: HTMLElement, x: number, y: number) =>
      (el.style.transform = `translate(${x}px,${y}px) translate(-50%,-50%)`)
    const figures: { el: HTMLElement; x: number; y: number }[] = []
    for (const [key, el] of this.tags) {
      if (key === "north") {
        const q = this.camera.position.clone().sub(this.orbit.target)
        const a = (Math.atan2(q.x, q.z) * 180) / Math.PI
        el.style.transform = `rotate(${(this.plan?.site.north ?? 0) + a}deg)`
        continue
      }
      const at = this.anchor(key)?.project(this.camera)
      const hidden = !at || at.z > 1
      el.style.visibility = hidden ? "hidden" : "visible"
      if (!at) continue
      const x = ((at.x + 1) / 2) * w
      const y = ((1 - at.y) / 2) * h
      if (key.startsWith("energy:") && key !== "energy:meter" && !hidden)
        figures.push({ el, x, y })
      else put(el, x, y)
    }
    // The figures of the energy make room for each other, from the top one down.
    const taken: { x: number; y: number; w: number; h: number }[] = []
    for (const { el, x, y } of figures.sort((a, b) => a.y - b.y)) {
      const own = { x, y, w: el.offsetWidth + 4, h: el.offsetHeight + 4 }
      for (const t of taken.sort((a, b) => a.y - b.y))
        if (
          Math.abs(t.x - x) < (t.w + own.w) / 2 &&
          Math.abs(t.y - own.y) < (t.h + own.h) / 2
        )
          own.y = t.y + (t.h + own.h) / 2
      taken.push(own)
      put(el, x, own.y)
    }
  }

  // ---------- The devices ----------

  private setDevices(
    list: PlacedDevice[],
    live: ReadonlyMap<number, LiveLook>,
    built: Set<string>,
    land: boolean
  ) {
    let changed = false
    const kept = new Set<number>()
    for (const placed of list) {
      const state = live.get(placed.device_id)
      if (!state) continue
      kept.add(placed.device_id)
      const known = this.devices.get(placed.device_id)
      const moved =
        !known ||
        known.placed !== placed ||
        known.live.look !== state.look ||
        (placed.level ? built.has(placed.level) : land)
      if (moved) {
        changed = true
        this.put(placed, state)
      } else known.live = state
    }
    for (const [id, d] of this.devices)
      if (!kept.has(id)) {
        remove(d.model.o)
        this.devices.delete(id)
        changed = true
      }
    return changed
  }

  private put(placed: PlacedDevice, live: LiveLook) {
    const known = this.devices.get(placed.device_id)
    remove(known?.model.o)
    this.devices.delete(placed.device_id)
    const level = this.house.levels.get(placed.level ?? "")
    const g = placed.level ? level?.g : this.house.land?.g
    if (!g) return
    const inLevel = level?.level ?? null
    const room = inLevel && roomAt(inLevel, [placed.x, placed.y])
    const at = new THREE.Vector3(placed.x, placed.h, placed.y)
    let rot = placed.rot
    let frame: ShutterFrame | undefined
    if (live.look === "shutter" && inLevel) {
      const o = nearestOpening(inLevel, [placed.x, placed.y])
      if (o) {
        const [x, y] = openingMiddle(o)
        const off = o.off ?? 0
        at.set(o.axis === "x" ? x : x + off, 0, o.axis === "x" ? y + off : y)
        rot = o.axis === "x" ? 0 : 90
        const [bottom, top] = openingHeights(o)
        frame = { w: o.w, bottom, top }
      } else at.y = 0
    }
    if (!inLevel || room?.out) at.y -= 0.17
    const ceiling = inLevel?.h ?? 2.5
    const model = buildDevice(
      this.paint,
      live.look,
      ceiling - placed.h,
      frame,
      placed.aim
    )
    model.o.position.copy(at)
    model.o.rotation.y = (-rot * Math.PI) / 180
    const hit = new THREE.Mesh(
      new THREE.SphereGeometry(0.36, 8, 6),
      new THREE.MeshBasicMaterial({ visible: false })
    )
    if (live.look === "floor_lamp") hit.position.y = 1.3
    if (live.look === "shutter") hit.position.y = 1.3
    if (live.look.startsWith("stove")) hit.position.y = 0.4
    hit.userData.device = placed.device_id
    model.o.add(hit)
    if (this.style.still) {
      // A lamp does not shade its own light.
      for (const m of model.glow) m.castShadow = false
      if (live.family === "light")
        model.o.traverse((m) => (m.castShadow = false))
    }
    model.wind?.layers.set(1)
    g.add(model.o)
    const record = room ? this.house.rooms.get(room.id) : null
    this.devices.set(placed.device_id, {
      placed,
      model,
      live,
      room: placed.level ? (record ?? null) : (this.house.land?.room ?? null),
      g,
      hit,
    })
  }

  /** Shows the states, and the light the lamps give in their rooms. */
  private shine() {
    const lit = new Map<RoomRecord, Lamp[]>()
    this.lamps = []
    for (const d of this.devices.values()) {
      const lamp = showState(d.model, d.live)
      if (!lamp) continue
      this.lamps.push({ g: d.g, ...lamp })
      if (!d.room) continue
      const own = lit.get(d.room)
      if (own) own.push(lamp)
      else lit.set(d.room, [lamp])
    }
    const linked = [...this.house.items.values()].flatMap((r) => {
      const live = this.live.get(r.item.device_id ?? -1)
      return live ? [{ r, live }] : []
    })
    for (const { r, live } of linked) {
      if (live.family !== "light" || !live.on) continue
      const lamp = this.house.lampOf(r, live)
      this.lamps.push({ g: r.g, ...lamp })
      const room = this.house.rooms.get(r.roomId)
      if (!room) continue
      const own = lit.get(room)
      if (own) own.push(lamp)
      else lit.set(room, [lamp])
    }
    const night = this.o.night
    for (const r of this.house.rooms.values()) {
      const own = (lit.get(r) ?? []).slice(0, LAMPS)
      const mix = new THREE.Color(0)
      for (let i = 0; i < LAMPS; i++) {
        const l = own[i] as Lamp | undefined
        r.lamps.pos.value[i].copy(l?.at ?? new THREE.Vector3(0, -99, 0))
        r.lamps.col.value[i].copy(l?.color ?? new THREE.Color(0))
        r.lamps.dir.value[i].copy(l?.dir ?? new THREE.Vector3())
        if (l) mix.add(l.color)
      }
      r.halo.visible = own.length > 0
      // The real styles light each surface by itself.
      if (this.style.lush) continue
      for (const m of r.stuff) {
        m.material.emissive.copy(m.material.color).multiply(mix)
        m.material.emissiveIntensity = this.style.wire
          ? 0.5
          : night
            ? 0.2
            : 0.05
      }
    }
    for (const r of this.house.items.values()) {
      const live = this.live.get(r.item.device_id ?? -1)
      this.house.showLight(r, live)
      this.house.showCharge(r, live && CHARGE[live.charge ?? ""])
    }
  }

  /** The style has its light. */
  private lit = false
  /** The sun is where the weather puts it. */
  private realSun = false

  private followEye() {
    if (!this.realSun)
      this.sun.position.set(...sunBeside(this.orbit.getAzimuthalAngle()))
  }

  private light(old?: SceneOptions) {
    this.lit = true
    const q = this.o.night ? this.style.night : this.style.day
    const { sky, night, view } = this.o
    const dim = DIM[sky?.kind ?? "clear"]
    this.sky.intensity = q.sky * dim.sky
    this.sky.color.set(q.skyColor)
    this.sky.groundColor.set(q.groundColor)
    this.sun.intensity = q.sun * dim.sun
    this.sun.color.set(q.sunColor)
    // A building seen alone does not stand as on the land.
    const alone = view === "site" ? 0 : (this.seen?.b.rot ?? 0)
    const from =
      !night &&
      sky?.sun &&
      sunFrom(sky.sun, (this.plan?.site.north ?? 0) - alone)
    this.realSun = !!from
    this.followEye()
    if (from) {
      this.sun.position.set(...from).multiplyScalar(40)
      this.sun.color.lerp(EVENING, Math.max(0, 0.55 - from[1]))
    }
    this.downpour(!!from && from[1] > 0.35, old)
    this.scene.environmentIntensity = q.reflections
    this.r.toneMappingExposure = q.exposure
    const n = this.o.night ? 1 : 0
    this.house.warm.value = this.style.still
      ? (this.style.still.warm?.[n] ?? 0)
      : n
        ? 1.7
        : 0.3
    for (const r of this.house.rooms.values())
      r.halo.material.uniforms.gain.value = q.glow
    const { wire } = this.style
    const outside = [
      ...this.house.outside.map((x) => x.o),
      ...(this.house.land?.g.children ?? []).filter(
        (x) => x !== this.energy?.g
      ),
    ]
    if (!wire) for (const o of outside) wet(o, sky?.kind ?? null)
    if (!wire) return
    this.ink?.color.set(wire.line[n])
    this.scene.traverse((x) => {
      const m = (x as THREE.Mesh).material as THREE.Material | undefined
      if (m && !Array.isArray(m) && m.userData.paper)
        (m as THREE.MeshStandardMaterial).color.set(wire.fill[n])
    })
  }

  /** The rain, the snow and the clouds over what is seen, and the fog around it. */
  private downpour(sunny: boolean, old?: SceneOptions) {
    const { sky, night, view } = this.o
    const kind = sky?.kind ?? "clear"
    const seen = this.seen
    const [w, d] = seen
      ? this.wide(seen.box)
      : [this.plan!.site.w, this.plan!.site.d]
    this.scene.fog =
      kind === "fog" ? new THREE.Fog(night ? "#1d2430" : "#aab3bf") : null
    const next = JSON.stringify([kind, night, sunny, view, w, d])
    if (old && next === this.falling) return
    this.falling = next
    this.weather.show(
      kind,
      night,
      sunny,
      seen
        ? { w: w + 7, d: d + 7, h: 6, dry: { w: w + 0.5, d: d + 0.5 } }
        : { w, d, h: 11, dry: null }
    )
  }
  private falling = ""

  /** What shines on the smooth surfaces: a clear sky over a darker ground. */
  private reflect() {
    if (!this.style.day.reflections) return
    const maker = new THREE.PMREMGenerator(this.r)
    const room = new THREE.Scene()
    const face = (
      color: string,
      force: number,
      size: Point | [number, number, number],
      at: [number, number, number]
    ) => {
      const m = new THREE.Mesh(
        new THREE.BoxGeometry(...size),
        new THREE.MeshBasicMaterial({
          color: new THREE.Color(color).multiplyScalar(force),
          side: THREE.DoubleSide,
        })
      )
      m.position.set(...at)
      room.add(m)
    }
    face("#cfdcf2", 0.9, [20, 20, 20], [0, 0, 0])
    face("#fff6e6", 5, [7, 0.1, 7], [0, 8, 0])
    face("#ffffff", 3, [0.1, 6, 6], [-9, 3, 2])
    face("#a99c88", 0.5, [18, 0.1, 18], [0, -8, 0])
    this.scene.environment = maker.fromScene(room, 0.04).texture
    maker.dispose()
    for (const m of [...room.children]) remove(m)
  }

  private outlineMaterial() {
    const m = new THREE.MeshBasicMaterial({
      color: "#20253c",
      side: THREE.BackSide,
    })
    m.onBeforeCompile = (s) => {
      s.vertexShader = s.vertexShader.replace(
        "#include <begin_vertex>",
        "vec3 transformed = position + normalize(normal)*.032;"
      )
    }
    m.userData.shared = true
    return m
  }

  /** The lines of the drawn styles, and the lamps of each surface, on what is new. */
  private dress() {
    if (this.style.lush)
      for (const r of this.house.rooms.values())
        for (const m of r.stuff) m.material.userData.lamps ??= r.lamps
    const { ink, outline } = this
    if (!ink && !outline) return
    const bare: THREE.Mesh[] = []
    this.scene.traverse((x) => {
      const m = x as THREE.Mesh
      const material = m.material as THREE.Material | undefined
      if (!m.isMesh || m.userData.inked) return
      if (material?.userData.drawn && !material.transparent) bare.push(m)
    })
    for (const m of bare) {
      m.userData.inked = true
      let line: THREE.Object3D
      const cut = (m.userData.cut ?? m.userData.over) as THREE.Plane | undefined
      if (cut) line = this.cutLines(m, cut)
      else if (ink)
        line = new THREE.LineSegments(
          new THREE.EdgesGeometry(m.geometry, 25),
          ink
        )
      else if (/Shape|Plane/.test(m.geometry.type)) continue
      else line = new THREE.Mesh(m.geometry, outline)
      line.raycast = () => {}
      m.add(line)
    }
  }

  /** The lines of an imported floor, cut with it. */
  private cutLines(m: THREE.Mesh, cut: THREE.Plane) {
    if (!this.ink) {
      const outline = this.outlineMaterial()
      outline.userData.shared = false
      outline.clippingPlanes = [cut]
      return new THREE.Mesh(m.geometry, outline)
    }
    const ink = new THREE.LineBasicMaterial({ clippingPlanes: [cut] })
    // The night changes them all.
    ink.color = this.ink.color
    return new THREE.LineSegments(new THREE.EdgesGeometry(m.geometry, 25), ink)
  }

  // ---------- The views ----------

  private showOpenings() {
    for (const h of this.house.holes) {
      h.open.visible = this.o.openings
      h.plain.visible = !this.o.openings
    }
  }

  /** The building seen, unless it is the whole land. */
  private get seen() {
    const { view } = this.o
    return (
      this.house.buildings.get(view) ??
      this.house.buildings.get(this.house.levels.get(view)?.buildingId ?? "")
    )
  }

  private show() {
    const { view, together, top, edit, roofs = true } = this.o
    const site = view === "site"
    const seen = site ? undefined : this.seen
    const level =
      seen && view !== seen.b.id ? this.house.levels.get(view) : null
    const spread = !!seen && !level && !together
    if (this.house.land) this.house.land.g.visible = site
    for (const b of this.house.buildings.values()) {
      b.G.visible = site || b === seen
      this.settle(b.b, site)
      b.lawn.visible = !site && !(level && level.rank < 0)
      const see = spread && b.low < 0
      b.lawn.material.transparent = see
      b.lawn.material.opacity = see ? 0.28 : 1
      b.lawn.material.depthWrite = !see
      for (const l of b.levels) {
        const roof = !l.level
        l.g.visible =
          (roofs || !roof) &&
          (site
            ? l.rank >= 0
            : !level ||
              (l.rank <= level.rank && (l.rank >= 0 || level.rank < 0)))
        l.to = l.z + (spread ? l.rank * 2.5 : 0)
      }
      // Spread out, one sees under the slopes.
      for (const g of b.gables) g.visible = site || !!together
    }
    for (const r of this.house.roofs) r.g.visible = roofs
    const garden = site || (!level && !!together)
    this.house.showLand()
    for (const x of this.house.gardens) {
      const b = this.house.buildings.get(x.buildingId)
      // Under a cellar seen, or what is spread out over one, the ground would hide it.
      const under = level ? level.rank < 0 : !!b && b.low < 0
      x.g.visible = garden || (x.ground && !under)
      x.tall.visible = garden
      x.patch.visible = !garden
      if (b && x.ground && x.g.visible) b.lawn.visible = false
    }
    const lying = new Set(
      this.house.gardens.filter((x) => x.g.visible).map((x) => x.levelId)
    )
    for (const i of this.house.items.values())
      if (i.garden)
        i.o.visible =
          garden ||
          edit === "furniture" ||
          (i.low && !!i.levelId && lying.has(i.levelId))
    this.energy?.showRoofs(roofs)
    const now = JSON.stringify([
      view,
      together,
      top,
      seen?.box,
      seen?.high,
      site && [this.plan?.site.w, this.plan?.site.d],
    ])
    if (now === this.framed) {
      this.slide(true)
      this.marks()
      return
    }
    const first = !this.framed
    this.framed = now
    this.turned = false
    const reach = site
      ? Math.max(this.plan!.site.w, this.plan!.site.d) * 0.62
      : seen
        ? Math.max(16, Math.hypot(...this.wide(seen.box)) * 0.8 + 4)
        : 16
    const area = this.sun.shadow.camera
    Object.assign(area, {
      left: -reach,
      right: reach,
      top: reach,
      bottom: -reach,
      far: 90,
    })
    area.updateProjectionMatrix()
    const polar = top ? 0.02 : site ? (edit ? 0.72 : 0.9) : level ? 0.82 : 0.98
    if (site || !seen) {
      const { w, d } = this.plan!.site
      const at = new THREE.Vector3(0, 0.5, 0)
      this.frame = { at, r: Math.hypot(w, d) * 0.47, polar }
    } else if (level) {
      const own = (level.level && levelBox(level.level)) ?? seen.box
      const at = new THREE.Vector3(
        (own.x0 + own.x1 - seen.box.x0 - seen.box.x1) / 2,
        level.z + 0.5,
        (own.y0 + own.y1 - seen.box.y0 - seen.box.y1) / 2
      )
      const r = Math.hypot(...this.wide(own)) * 0.55 + 1
      this.frame = { at, r, polar }
    } else {
      const lo = seen.levels[0].to
      const hi = seen.levels.at(-1)!.to + (together ? 0 : 1.6)
      const at = new THREE.Vector3(0, (lo + hi) / 2, 0)
      const wide = Math.hypot(...this.wide(seen.box))
      const r = Math.max(wide * (spread ? 0.85 : 0.65), (hi - lo) / 2 + 2)
      this.frame = { at, r, polar }
    }
    this.aim()
    this.slide(first || site || still())
    this.marks()
  }

  private wide = (b: { x0: number; y0: number; x1: number; y1: number }) =>
    [b.x1 - b.x0, b.y1 - b.y0] as Point

  /** Puts a building at its place on the land, or alone in the middle. */
  private settle(b: PlanBuilding, site: boolean) {
    const r = this.house.buildings.get(b.id)
    if (!r || !this.plan) return
    const { w, d } = this.plan.site
    if (site) {
      r.G.rotation.y = (-b.rot * Math.PI) / 180
      r.G.position.set(b.x - w / 2, 0, b.y - d / 2)
    } else {
      const { x0, x1, y0, y1 } = r.box
      r.G.rotation.y = 0
      r.G.position.set(-(x0 + x1) / 2, 0, -(y0 + y1) / 2)
    }
    this.house.land?.g.position.set(-w / 2, 0, -d / 2)
  }

  /** Brings the floors to their places. */
  private slide(now: boolean) {
    cancelAnimationFrame(this.sliding)
    const moves = [...this.house.levels.values()].map((l) => ({
      l,
      from: l.g.position.y,
    }))
    if (now) {
      for (const { l } of moves) l.g.position.y = l.to
      return
    }
    const start = performance.now()
    const go = (t: number) => {
      if (this.gone) return
      const k = Math.min(1, Math.max(0, t - start) / 500)
      const e = 1 - (1 - k) ** 3
      for (const { l, from } of moves) l.g.position.y = from + (l.to - from) * e
      this.draw()
      if (k < 1) this.sliding = requestAnimationFrame(go)
    }
    this.sliding = requestAnimationFrame(go)
  }

  private aim() {
    if (!this.frame) return
    const { at, r, polar } = this.frame
    const around = this.o.top ? 0 : 0.62
    const half = Math.atan(
      Math.tan((this.camera.fov * Math.PI) / 360) *
        Math.min(1, this.camera.aspect * 0.92)
    )
    const far = (r / Math.sin(half)) * 0.93 * (this.o.zoom ?? 1)
    this.orbit.target.copy(at)
    this.camera.position.set(
      at.x + far * Math.sin(polar) * Math.sin(around),
      at.y + far * Math.cos(polar),
      at.z + far * Math.sin(polar) * Math.cos(around)
    )
    this.orbit.update()
  }

  private resize() {
    const w = this.el.clientWidth
    const h = this.el.clientHeight
    if (!w || !h) return
    this.r.setSize(w, h, false)
    this.camera.aspect = w / h
    this.camera.updateProjectionMatrix()
    if (!this.turned) this.aim()
    this.draw()
  }

  /** Closer (under 1) or further. */
  zoom(k: number) {
    const q = this.camera.position.clone().sub(this.orbit.target)
    this.camera.position.copy(this.orbit.target).add(q.multiplyScalar(k))
    this.turned = true
    this.orbit.update()
  }

  // ---------- The marks around what is chosen ----------

  private marks() {
    remove(this.mark)
    this.mark = this.knob = null
    const { edit, selected, view } = this.o
    if (selected === null || selected === undefined || !edit) return
    if (edit === "buildings" && view === "site") this.markBuilding()
    if (edit === "furniture") this.markItem()
    if (edit === "devices") this.markDevice()
    const mark = this.mark as THREE.Object3D | null
    mark?.traverse((m) => {
      m.layers.set(1)
      m.renderOrder = 9
      if (m !== this.knob) m.raycast = () => {}
    })
  }

  private markBuilding() {
    const r = this.house.buildings.get(String(this.o.selected))
    if (!r) return
    const g = new THREE.Group()
    const { x0, x1, y0, y1 } = r.box
    const m = new THREE.MeshBasicMaterial({ color: ACCENT })
    const bar = (w: number, d: number, x: number, z: number) => {
      const o = new THREE.Mesh(new THREE.BoxGeometry(w, 0.08, d), m)
      o.position.set(x, 0, z)
      g.add(o)
    }
    const [cx, cz] = [(x0 + x1) / 2, (y0 + y1) / 2]
    const [w, d] = [x1 - x0 + 1.1, y1 - y0 + 1.1]
    bar(w, 0.14, cx, y0 - 0.55)
    bar(w, 0.14, cx, y1 + 0.55)
    bar(0.14, d, x0 - 0.55, cz)
    bar(0.14, d, x1 + 0.55, cz)
    // In front of the building: turns it.
    bar(0.1, 1.5, cx, y1 + 1.3)
    this.knob = new THREE.Mesh(new THREE.SphereGeometry(0.5, 24, 16), m)
    this.knob.position.set(cx, 0.15, y1 + 2.25)
    g.add(this.knob)
    g.position.y = -0.12
    r.G.add(g)
    this.mark = g
  }

  private markItem() {
    const r = this.house.items.get(String(this.o.selected))
    if (!r) return
    const g = new THREE.Group()
    const corners = this.house.footprint(
      r.item,
      this.house.levels.get(r.levelId ?? "")?.level?.model
    )
    const m = new THREE.MeshBasicMaterial({
      color: ACCENT,
      depthTest: false,
      transparent: true,
    })
    corners.forEach((p, i) => {
      const q = corners[(i + 1) % 4]
      const l = Math.hypot(q[0] - p[0], q[1] - p[1])
      const o = new THREE.Mesh(new THREE.BoxGeometry(l + 0.05, 0.02, 0.05), m)
      o.position.set((p[0] + q[0]) / 2, 0.03, (p[1] + q[1]) / 2)
      o.rotation.y = -Math.atan2(q[1] - p[1], q[0] - p[0])
      g.add(o)
    })
    g.position.copy(r.o.position)
    r.g.add(g)
    this.mark = g
  }

  private markDevice() {
    const d = this.devices.get(Number(this.o.selected))
    if (!d) return
    const g = new THREE.Group()
    const h = Math.max(0.02, d.live.look === "shutter" ? 0 : d.placed.h)
    const ring = new THREE.Mesh(
      new THREE.RingGeometry(0.3, 0.36, 40),
      new THREE.MeshBasicMaterial({
        color: ACCENT,
        transparent: true,
        depthTest: false,
      })
    )
    ring.rotation.x = -Math.PI / 2
    ring.position.y = 0.03 - h
    const line = new THREE.Line(
      new THREE.BufferGeometry().setFromPoints([
        new THREE.Vector3(0, 0.03 - h, 0),
        new THREE.Vector3(),
      ]),
      new THREE.LineBasicMaterial({
        color: ACCENT,
        depthTest: false,
        transparent: true,
      })
    )
    g.add(ring, line)
    for (const way of aimOf(d.live.look, d.placed.aim)?.ways ?? []) {
      const to = new THREE.Vector3(...way).normalize()
      const arrow = new THREE.ArrowHelper(
        to.applyQuaternion(d.model.o.quaternion),
        new THREE.Vector3(),
        1.3,
        ACCENT,
        0.3,
        0.2
      )
      for (const m of [arrow.line.material, arrow.cone.material].flat())
        Object.assign(m, { depthTest: false, transparent: true })
      g.add(arrow)
    }
    g.position.copy(d.model.o.position)
    d.g.add(g)
    this.mark = g
  }

  // ---------- Pointing ----------

  private point(x: number, y: number) {
    const r = this.r.domElement.getBoundingClientRect()
    this.ray.setFromCamera(
      new THREE.Vector2(
        ((x - r.left) / r.width) * 2 - 1,
        1 - ((y - r.top) / r.height) * 2
      ),
      this.camera
    )
  }

  /** Where the pointer meets a height, in the frame of a floor or of the land. */
  private meet(g: THREE.Object3D, h: number): Point | null {
    const at = g.getWorldPosition(new THREE.Vector3())
    const p = this.ray.ray.intersectPlane(
      new THREE.Plane(UP, -(at.y + h)),
      new THREE.Vector3()
    )
    if (!p) return null
    g.worldToLocal(p)
    return [p.x, p.z]
  }

  /** Whether a point of the screen is on the view. */
  covers(x: number, y: number) {
    const r = this.r.domElement.getBoundingClientRect()
    return x >= r.left && x <= r.right && y >= r.top && y <= r.bottom
  }

  /** The place on the floor (or the land) seen under a point of the screen. `between`: also where
   * the floor has no room. */
  spotAt(x: number, y: number, between = false): Spot | null {
    this.point(x, y)
    return this.spot() ?? this.wallSpot(between)
  }

  /** Aimed at a wall, the pointer meets the ground behind it: the room is on this side. */
  private wallSpot(between: boolean): Spot | null {
    const { view } = this.o
    const l = this.house.levels.get(view)
    if (!l?.level) return null
    const { level } = l
    const p = this.meet(l.g, 0)
    // A part of an imported floor that was not found to be a room.
    if (between && p && !nearestInside(level, p, 0.3) && this.onFloor(l, p))
      return { level: view, x: p[0], y: p[1] }
    // Its back walls are cut too when they were not found.
    const model = this.house.models.find((m) => m.levelId === view)
    const top = model && !model.stands ? CUT : level.h
    for (let h = 0.15; h <= top; h += 0.15) {
      const spot = this.spot(h)
      if (spot) return spot
    }
    const near = p && nearestInside(level, p)
    if (near) return { level: view, x: near[0], y: near[1] }
    const box = between && levelBox(level)
    return p &&
      box &&
      p[0] > box.x0 &&
      p[0] < box.x1 &&
      p[1] > box.y0 &&
      p[1] < box.y1
      ? { level: view, x: p[0], y: p[1] }
      : null
  }

  /** Whether an imported floor has its ground there. */
  private onFloor(l: LevelRecord, [x, y]: Point) {
    const model = this.house.models.find((m) => m.levelId === l.id)
    if (!model) return false
    l.g.updateWorldMatrix(true, true)
    const down = new THREE.Raycaster(
      l.g.localToWorld(new THREE.Vector3(x, 0.1, y)),
      new THREE.Vector3(0, -1, 0),
      0,
      0.3
    )
    const hits: THREE.Intersection[] = []
    // The pointer goes through these: they are asked by hand.
    for (const m of model.groups[0].children)
      if (m instanceof THREE.Mesh)
        THREE.Mesh.prototype.raycast.call(m, down, hits)
    return hits.length > 0
  }

  private spot(h = 0): Spot | null {
    const { view } = this.o
    if (view === "site") {
      const p = this.house.land && this.meet(this.house.land.g, h - 0.2)
      const site = this.plan!.site
      if (
        !p ||
        !inside(
          [
            [0, 0],
            [site.w, 0],
            [site.w, site.d],
            [0, site.d],
          ],
          p
        )
      )
        return null
      return { x: p[0], y: p[1] }
    }
    const l = this.house.levels.get(view)
    const p = l?.level && this.meet(l.g, h)
    if (!p || !roomAt(l.level!, p)) return null
    return { level: view, x: p[0], y: p[1] }
  }

  private under(): { item: PlanItem; at: THREE.Vector3 } | null {
    const level = this.o.view === "site" ? null : this.o.view
    const near = [...this.house.items.values()].filter(
      (i) => i.levelId === level
    )
    const hit = this.ray.intersectObjects(
      near.map((i) => i.o),
      true
    )[0]
    for (let o: THREE.Object3D | null = hit?.object ?? null; o; o = o.parent) {
      const found = near.find((i) => i.o === o)
      if (found) return { item: found.item, at: hit.point.clone() }
    }
    return null
  }

  private onBuildingHit() {
    const all = [...this.house.buildings.values()]
    const hit = this.ray.intersectObjects(
      all.map((b) => b.hit),
      false
    )[0]
    return all.find((b) => b.hit === hit?.object)
  }

  private onDeviceHit() {
    const { view } = this.o
    const seen = this.seen
    const near = [...this.devices.values()].filter((d) => {
      if (view === "site") return !d.placed.level
      if (!d.placed.level) return false
      return seen?.b.id === view
        ? this.house.levels.get(d.placed.level)?.buildingId === view
        : d.placed.level === view
    })
    const hit = this.ray.intersectObjects(
      near.map((d) => d.hit),
      false
    )[0]
    return hit ? near.find((d) => d.hit === hit.object) : undefined
  }

  /** The device shown by the piece of furniture under the pointer. */
  private onLinkedHit() {
    const { view } = this.o
    const near = [...this.house.items.values()].filter((i) => {
      if (!this.live.has(i.item.device_id ?? -1)) return false
      if (view === "site" || !i.levelId) return view === "site" && !i.levelId
      const level = this.house.levels.get(i.levelId)
      return i.levelId === view || level?.buildingId === view
    })
    const hit = this.ray.intersectObjects(
      near.map((i) => i.o),
      true
    )[0]
    for (let o: THREE.Object3D | null = hit?.object ?? null; o; o = o.parent) {
      const found = near.find((i) => i.o === o)
      if (found) return found.item.device_id
    }
    return undefined
  }

  private tap() {
    const { view, edit } = this.o
    if (edit === "furniture")
      return this.events.onItem?.(this.under()?.item.id ?? null)
    const device = edit === "buildings" ? undefined : this.onDeviceHit()
    if (device) return this.events.onDevice?.(device.placed.device_id)
    const linked = edit ? undefined : this.onLinkedHit()
    if (linked) return this.events.onDevice?.(linked)
    if (view === "site")
      return this.events.onBuilding?.(this.onBuildingHit()?.b.id ?? null)
    const seen = this.seen
    const rooms = [...this.house.rooms.values()].filter((r) =>
      seen?.b.id === view
        ? this.house.levels.get(r.levelId ?? "")?.buildingId === view
        : r.levelId === view
    )
    const hit = this.ray.intersectObjects(
      rooms.map((r) => r.floor),
      false
    )[0]
    const room = rooms.find((r) => r.floor === hit?.object)
    if (room) this.events.onRoom?.(room.id)
  }

  // ---------- Dragging ----------

  private onDown = (e: PointerEvent) => {
    if (e.button) return
    this.down = [e.clientX, e.clientY]
    const { edit, view, selected } = this.o
    if (!edit || !e.isPrimary) return
    this.point(e.clientX, e.clientY)
    if (edit === "furniture") {
      const { item, at } = this.under() ?? {}
      const g = item && this.house.items.get(item.id)?.g
      if (!at || !g) return
      const { x, y: h, z } = g.worldToLocal(at)
      this.held = { kind: "item", item, dx: item.x - x, dy: item.y - z, h }
      this.events.onItem?.(item.id)
    } else if (edit === "devices") {
      const d = this.onDeviceHit()
      if (!d) return
      this.held = { kind: "device", placed: d.placed }
      this.events.onDevice?.(d.placed.device_id)
    } else if (edit === "models") {
      const from = this.onGround()
      if (!from) return
      this.held = { kind: "models", from, by: [0, 0] }
    } else if (view === "site") {
      const spin =
        !!this.knob && !!this.ray.intersectObject(this.knob, false).length
      const r = spin
        ? this.house.buildings.get(String(selected))
        : this.onBuildingHit()
      const p = r && this.meet(this.house.land!.g, -0.2)
      if (!p) return
      const [x, y] = buildingCentre(r.b)
      this.held = { kind: "building", b: r.b, dx: x - p[0], dy: y - p[1], spin }
      if (!spin) this.events.onBuilding?.(r.b.id)
    }
    this.orbit.enabled = false
    this.r.domElement.setPointerCapture(e.pointerId)
  }

  private onMove = (e: PointerEvent) => {
    const held = this.held
    if (!held || !this.down) return
    // A tap that trembles moves nothing.
    if (Math.hypot(e.clientX - this.down[0], e.clientY - this.down[1]) < 4)
      return
    this.point(e.clientX, e.clientY)
    if (held.kind === "building") this.dragBuilding(held)
    if (held.kind === "item") this.dragItem(held)
    if (held.kind === "device") this.dragDevice(held)
    if (held.kind === "models") this.dragModels(held)
  }

  /** Where the pointer meets the ground of the lowest floor moved. */
  private onGround() {
    const l = this.house.levels.get((this.o.moving ?? "").split(" ")[0])
    return l ? this.meet(l.g, 0) : null
  }

  private dragModels(held: Extract<Held, { kind: "models" }>) {
    const p = this.onGround()
    if (!p) return
    const by = (k: 0 | 1) => round(p[k] - held.from[k])
    held.by = [by(0), by(1)]
    const moving = (this.o.moving ?? "").split(" ")
    for (const m of this.house.models)
      if (moving.includes(m.levelId))
        for (const g of m.groups) g.position.set(by(0), g.position.y, by(1))
    this.draw()
  }

  private dragBuilding(held: Extract<Held, { kind: "building" }>) {
    const p = this.meet(this.house.land!.g, -0.2)
    if (!p) return
    const { w, d } = this.plan!.site
    const c = buildingCentre(held.b)
    if (held.spin) {
      const a = Math.atan2(p[0] - c[0], p[1] - c[1])
      held.b = stand(held.b, c, turn(-Math.round((a * 36) / Math.PI) * 5))
    } else {
      const keep = (v: number, hi: number) =>
        round(Math.max(0, Math.min(hi, v)), 0.1)
      held.b = stand(held.b, [keep(p[0] + held.dx, w), keep(p[1] + held.dy, d)])
    }
    this.settle(held.b, true)
    this.draw()
  }

  private dragItem(held: Extract<Held, { kind: "item" }>) {
    const r = this.house.items.get(held.item.id)
    // At the height it was taken by: it stays under the pointer.
    const p = r && this.meet(r.g, held.h)
    if (!p) return
    const l = this.house.levels.get(this.o.view)
    const level = l?.level ?? null
    const at = {
      ...held.item,
      x: round(p[0] + held.dx, 0.05),
      y: round(p[1] + held.dy, 0.05),
    }
    const room = level && roomAt(level, [at.x, at.y])
    if (l && !room && !this.onFloor(l, [at.x, at.y])) return
    held.item = this.house.hold(at, level)
    r.item = held.item
    this.house.pose(r.o, held.item, !!room && !room.out)
    this.marks()
    this.draw()
  }

  private dragDevice(held: Extract<Held, { kind: "device" }>) {
    const d = this.devices.get(held.placed.device_id)
    if (!d) return
    // At its height: it stays under the pointer.
    const p =
      this.spot(d.live.look === "shutter" ? 1 : held.placed.h) ??
      this.wallSpot(true)
    if (!p) return
    held.placed = this.fit(
      { ...held.placed, x: round(p.x, 0.05), y: round(p.y, 0.05) },
      d.live.look
    )
    this.put(held.placed, d.live)
    this.dress()
    this.shine()
    this.marks()
    this.draw()
  }

  /** To the right and towards the eye as the home is seen, along the walls of a floor (none: of the land). */
  ways(level: string | undefined): { right: Point; near: Point } {
    const g = level ? this.house.levels.get(level)?.g : this.house.land?.g
    const v = new THREE.Vector3().setFromMatrixColumn(
      this.camera.matrixWorld,
      0
    )
    if (g)
      v.applyQuaternion(g.getWorldQuaternion(new THREE.Quaternion()).invert())
    const right: Point =
      Math.abs(v.x) >= Math.abs(v.z)
        ? [Math.sign(v.x) || 1, 0]
        : [0, Math.sign(v.z)]
    return { right, near: [-right[1], right[0]] }
  }

  /** A device against the wall it is near, when its look hangs on walls. */
  fit(placed: PlacedDevice, look: LiveLook["look"]): PlacedDevice {
    const level = levelOf(this.plan!, placed.level)?.level
    if (!level) return placed
    const at: Point = [placed.x, placed.y]
    // An imported floor may have no window there for a shutter.
    const near =
      look === "shutter"
        ? !nearestOpening(level, at) && againstWall(level, at, 1)
        : ON_WALL.has(look) && againstWall(level, at)
    return near ? { ...placed, ...near } : placed
  }

  /** Width, height and depth of a model, in metres. */
  sizeOf(kind: string, model?: string): [number, number, number] {
    const s = this.house.size(kind, model).getSize(new THREE.Vector3())
    return [s.x || 1, s.y || 1, s.z || 1]
  }

  /** A piece of furniture kept between the walls. */
  hold(item: PlanItem, levelId: string | undefined): PlanItem {
    return this.house.hold(item, levelOf(this.plan!, levelId)?.level ?? null)
  }

  private onUp = (e: PointerEvent) => {
    const held = this.held
    const down = this.down
    this.onCancel()
    if (held?.kind === "building") {
      if (held.b !== this.house.buildings.get(held.b.id)?.b)
        this.events.onBuildingMoved?.(held.b)
      return
    }
    if (held?.kind === "item") {
      const known = this.plan && this.findItem(held.item.id)
      if (known !== held.item) this.events.onItemMoved?.(held.item)
      return
    }
    if (held?.kind === "device") {
      if (!this.plan?.devices.includes(held.placed))
        this.events.onDeviceMoved?.(held.placed)
      return
    }
    if (held?.kind === "models") {
      if (held.by[0] || held.by[1]) this.events.onModelsMoved?.(...held.by)
      return
    }
    if (!down) return
    if (Math.hypot(e.clientX - down[0], e.clientY - down[1]) > 5) return
    this.point(e.clientX, e.clientY)
    this.tap()
  }

  private findItem(id: string) {
    const levels = this.plan!.buildings.flatMap((b) => b.levels)
    return [this.plan!.site, ...levels]
      .flatMap((l) => l.items)
      .find((i) => i.id === id)
  }

  private onCancel = () => {
    this.held = null
    this.down = null
    this.orbit.enabled = true
  }

  // ---------- Drawing ----------

  private onVisible = () => {
    if (!document.hidden) this.next()
  }

  /** What is seen changed. */
  private draw() {
    this.soft?.restart(true)
    this.next()
  }

  private next() {
    if (this.raf || this.gone) return
    this.raf = requestAnimationFrame((t) => {
      this.raf = 0
      this.render(t)
    })
  }

  private shot(): Shot {
    // The outside walls between the eye and the rooms go down.
    const eye = this.camera.position.clone().sub(this.orbit.target).setY(0)
    eye.normalize()
    const site = this.o.view === "site"
    let key = ""
    const before = (out: THREE.Vector3) => out.dot(eye) > 0.12
    for (const w of this.house.walls) {
      const front = !site && before(w.out)
      w.full.visible = !front
      w.foot.visible = front
      key += front ? 1 : 0
    }
    for (const m of this.house.models) {
      const l = this.house.levels.get(m.levelId)!
      const on = this.opened(l)
      m.cut.constant = on ? l.g.position.y + CUT : 1e4
      m.over.constant = -(l.g.position.y + CUT + 0.01)
      key += on ? 1 : 0
    }
    for (const c of this.house.cutaways) {
      const on = this.opened(this.house.levels.get(c.levelId)!)
      const stands = !!c.out && !before(c.out)
      c.o.visible =
        c.as === "whole" ? !on || stands : on && stands === (c.as === "up")
      key += c.o.visible ? 1 : 0
    }
    if (this.style.lush)
      for (const r of this.house.rooms.values()) {
        r.g.updateWorldMatrix(true, false)
        r.lamps.inv.value.copy(r.g.matrixWorld).invert()
      }
    return {
      camera: this.camera,
      sun: this.sun,
      sky: this.sky,
      lamps: this.lamps.filter((l) => shows(l.g)),
      night: this.o.night,
      key,
      block: (on) => {
        for (const b of this.house.blockers)
          b.mesh.visible = on && !(b.plain && this.o.openings)
      },
    }
  }

  /** Its walls are cut to see inside: the floor seen, those spread out, the last without its roof. */
  private opened(l: LevelRecord) {
    const { view, together, roofs = true } = this.o
    if (view === "site") return false
    if (this.house.levels.has(view)) return l.id === view
    return !together || (!roofs && l === this.seen?.levels.at(-2))
  }

  private render(t: number) {
    if (this.gone || !this.plan) return
    const shot = this.shot()
    let more = false
    const { fog } = this.scene
    if (fog instanceof THREE.Fog) {
      const far = this.camera.position.distanceTo(this.orbit.target)
      fog.near = far * 0.6
      fog.far = far * 1.7
    }
    if (!still())
      for (const one of [this.weather, this.energy])
        if (one?.moving) {
          one.step(t / 1000)
          more = true
        }
    if (!still())
      for (const d of this.devices.values())
        if (d.model.step && d.live.on && shows(d.g)) {
          d.model.step(t / 1000)
          more = true
        }
    if (this.soft) {
      this.camera.layers.set(0)
      const finer = this.soft.draw(shot, 6)
      this.overlay()
      more ||= finer
    } else {
      this.camera.layers.enable(1)
      this.r.render(this.scene, this.camera)
    }
    this.place()
    if (more && !document.hidden) this.next()
  }

  /** The marks and the air, over the finished picture. */
  private overlay() {
    const { r, camera } = this
    r.shadowMap.autoUpdate = false
    r.autoClear = false
    r.setRenderTarget(null)
    r.clearDepth()
    camera.layers.set(1)
    r.render(this.scene, camera)
    camera.layers.enable(0)
    r.autoClear = true
    r.shadowMap.autoUpdate = true
  }

  /** The picture as it is once finished, for a thumbnail. */
  picture(): string {
    cancelAnimationFrame(this.sliding)
    for (const l of this.house.levels.values()) l.g.position.y = l.to
    this.render(0)
    if (this.soft) {
      this.camera.layers.set(0)
      this.soft.finish(this.shot())
      this.camera.layers.enable(1)
    }
    return this.r.domElement.toDataURL("image/webp", 0.85)
  }
}
