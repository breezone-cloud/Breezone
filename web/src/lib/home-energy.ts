import type { DeviceView, EnergyLive } from "@/lib/api"
import { chargerStatus } from "@/lib/charger"
import { hasTrait } from "@/lib/device-icons"
import {
  altitudes,
  buildingBox,
  indoor,
  inside,
  levelBox,
  linkedItems,
  normalize,
  roomAt,
  toSite,
  wallRuns,
  type HomePlan,
  type PlanBuilding,
  type Point,
} from "@/lib/home-plan"

// The energy of the home on its plan: what each room uses, and where the lines run on the land.

export type FlowId = "solar" | "grid" | "battery" | "car"

export type HomeEnergy = {
  /** W, for what is measured. Grid: drawn from it; battery: charging. */
  power: Partial<Record<FlowId | "home", number>>
  /** The charge of the battery, in %. */
  soc: number | null
  /** The car is plugged in. */
  plugged: boolean
  /** W by room of the plan. */
  rooms: ReadonlyMap<string, number>
  uses: { key: string; name: string; room: string | null; power: number }[]
  /** What no measure tells. */
  other: number | null
}

const state = (d: DeviceView) =>
  (d.available ? (d.state ?? {}) : {}) as Record<string, unknown>
const isCharger = (d: DeviceView) => hasTrait(d, "ev.charger")

const allRooms = (plan: HomePlan) =>
  plan.buildings.flatMap((b) => b.levels.flatMap((l) => l.rooms))

/** The room of the plan a device is in: where it is placed, else its room in Breezone. */
function roomOf(plan: HomePlan, devices: DeviceView[], id: number) {
  const at =
    plan.devices.find((p) => p.device_id === id) ??
    linkedItems(plan)
      .filter((x) => x.device_id === id)
      .map(({ item, level }) => ({ ...item, level }))[0]
  const level =
    at && plan.buildings.flatMap((b) => b.levels).find((l) => l.id === at.level)
  if (level) return roomAt(level, [at.x, at.y])?.id ?? null
  if (at) return null
  const room = devices.find((d) => d.id === id)?.room_id
  return ofRoom(plan, room)
}

const ofRoom = (plan: HomePlan, room: number | null | undefined) =>
  room === null || room === undefined
    ? null
    : (allRooms(plan).find((r) => r.room_id === room)?.id ?? null)

/**
 * What the measures say now, on the plan; null while they give no figure. They are those of this
 * server: what another one shares is left out.
 */
export function homeEnergy(
  plan: HomePlan,
  live: EnergyLive | undefined,
  shared: DeviceView[]
): HomeEnergy | null {
  if (!live) return null
  const devices = shared.filter((d) => d.node_id == null)
  const power: HomeEnergy["power"] = {}
  for (const k of ["solar", "grid", "battery", "home"] as const)
    if (live[k] !== null) power[k] = live[k]
  if (!Object.keys(power).length && !live.consumers.length) return null
  const chargers = devices.filter((d) => isCharger(d) && d.available)
  if (chargers.length)
    power.car = chargers.reduce((sum, d) => {
      const p = state(d).power
      return sum + (typeof p === "number" ? Math.abs(p) : 0)
    }, 0)
  const socs = devices.flatMap((d) => {
    const soc = hasTrait(d, "energy.battery") && state(d).soc
    return typeof soc === "number" ? [soc] : []
  })
  const rooms = new Map<string, number>()
  // A line told late says nothing of now.
  const uses = live.consumers
    .filter((c) => c.measured_at == null && c.power > 0)
    .map((c) => {
      const room =
        c.device_id !== null
          ? roomOf(plan, devices, c.device_id)
          : ofRoom(plan, c.room_id)
      if (room) rooms.set(room, (rooms.get(room) ?? 0) + c.power)
      const key = `${c.name}-${c.device_id}-${c.room_id}`
      return { key, name: c.name, room, power: c.power }
    })
  return {
    power,
    soc: socs.length ? socs.reduce((a, b) => a + b, 0) / socs.length : null,
    plugged: chargers.some((d) =>
      ["charging", "plugged", "paused"].includes(
        chargerStatus(state(d) as Parameters<typeof chargerStatus>[0]) ?? ""
      )
    ),
    rooms,
    uses,
    other: live.other !== null && live.other > 0 ? live.other : null,
  }
}

/** On the land: from left to right, up from the ground floor, from back to front. */
export type Place = [x: number, y: number, z: number]

/** Something standing on the land, its front looking to `rot` (as a piece of furniture). */
export type Stood = {
  at: Point
  rot: number
  /** A piece of furniture is already there. */
  own: boolean
}

export type PanelsSpot = {
  at: Place
  rot: number
  tilt: number
  columns: number
  rows: number
}

export type EnergyLayout = {
  building: string
  meter: Stood
  battery?: Stood
  /** None when they are furniture, or when the shape of the roof is not known. */
  panels?: PanelsSpot
  /** From the meter to the battery and the car, from the panels and the grid to the meter. */
  paths: Partial<Record<FlowId, Place[]>>
  /** Where the figures go. */
  labels: Partial<Record<FlowId | "meter" | "home", Place>>
}

/** A dot rolls on the land, a step under the floors. */
const GROUND = -0.06
const METER = { low: 1.05, high: 1.75, half: 0.25 }
const CLEAR = 0.35
/** The slope of `gableRoof` in `house.ts`. */
const SLOPE = 0.4

const add = (p: Point, u: Point, k: number): Point => [
  p[0] + u[0] * k,
  p[1] + u[1] * k,
]
const far = (a: Point, b: Point) => Math.hypot(a[0] - b[0], a[1] - b[1])
const spin = (deg: number, [x, y]: Point): Point => {
  const a = (deg * Math.PI) / 180
  return [x * Math.cos(a) - y * Math.sin(a), x * Math.sin(a) + y * Math.cos(a)]
}

/** A point of the land, in the frame of a building. */
const fromSite = (b: PlanBuilding, [x, y]: Point) =>
  spin(-b.rot, [x - b.x, y - b.y])

/** Ways on the land that go around the houses. */
export class Ways {
  private readonly step: number
  private readonly nx: number
  private readonly ny: number
  private readonly walls: Point[][]
  private readonly known = new Map<number, boolean>()
  private readonly car: Point | null

  /** `car`: gone around too. */
  constructor(plan: HomePlan, car: Point | null = null) {
    this.car = car
    const { w, d } = plan.site
    this.step = Math.max(0.5, Math.max(w, d) / 80)
    this.nx = Math.floor(w / this.step) + 1
    this.ny = Math.floor(d / this.step) + 1
    this.walls = plan.buildings.flatMap((b) =>
      indoor(b.levels[b.ground]).map((r) => r.poly.map((p) => toSite(b, p)))
    )
  }

  blocked(p: Point) {
    if (this.car && far(p, this.car) < 2.3) return true
    const around: Point[] = [[0, 0]]
    for (let i = 0; i < 8; i++) around.push(spin(i * 45, [CLEAR - 0.02, 0]))
    return around.some((o) =>
      this.walls.some((w) => inside(w, [p[0] + o[0], p[1] + o[1]]))
    )
  }

  straight(a: Point, b: Point) {
    const n = Math.max(1, Math.ceil(far(a, b) / 0.2))
    for (let i = 0; i <= n; i++) {
      const k = i / n
      if (this.blocked([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]))
        return false
    }
    return true
  }

  private at = (i: number): Point => [
    (i % this.nx) * this.step,
    Math.floor(i / this.nx) * this.step,
  ]

  private shut(i: number) {
    let v = this.known.get(i)
    if (v === undefined) this.known.set(i, (v = this.blocked(this.at(i))))
    return v
  }

  private nearest(p: Point) {
    let best = -1
    let d = Infinity
    for (let i = 0; i < this.nx * this.ny; i++) {
      const l = far(this.at(i), p)
      if (l < d && !this.shut(i)) {
        best = i
        d = l
      }
    }
    return best
  }

  /** The shortest way; straight when there is none. */
  between(a: Point, b: Point): Point[] {
    if (this.straight(a, b)) return [a, b]
    const [from, to] = [this.nearest(a), this.nearest(b)]
    if (from < 0 || to < 0) return [a, b]
    const cost = new Map([[from, 0]])
    const back = new Map<number, number>()
    const open = new Set([from])
    const goal = this.at(to)
    const rest = (i: number) => cost.get(i)! + far(this.at(i), goal)
    while (open.size) {
      let i = -1
      for (const j of open) if (i < 0 || rest(j) < rest(i)) i = j
      if (i === to) break
      open.delete(i)
      const [x, y] = [i % this.nx, Math.floor(i / this.nx)]
      for (let dx = -1; dx <= 1; dx++)
        for (let dy = -1; dy <= 1; dy++) {
          const [u, v] = [x + dx, y + dy]
          if (u < 0 || v < 0 || u >= this.nx || v >= this.ny) continue
          const j = v * this.nx + u
          if (this.shut(j)) continue
          const c = cost.get(i)! + Math.hypot(dx, dy) * this.step
          if (c >= (cost.get(j) ?? Infinity)) continue
          cost.set(j, c)
          back.set(j, i)
          open.add(j)
        }
    }
    if (!cost.has(to)) return [a, b]
    const way = [b]
    for (let i: number | undefined = to; i !== undefined; i = back.get(i))
      way.unshift(this.at(i))
    way.unshift(a)
    // Straight from corner to corner.
    const kept = [a]
    for (let i = 0; i < way.length - 1;) {
      let j = way.length - 1
      while (j > i + 1 && !this.straight(way[i], way[j])) j--
      kept.push(way[j])
      i = j
    }
    return kept
  }
}

/** Where things of a kind stand on the land, those of a floor above aside. */
function found(plan: HomePlan, kind: string) {
  const land = plan.site.items.map((i) => ({ i, b: null }))
  const inside = plan.buildings.flatMap((b) =>
    b.levels[b.ground].items.map((i) => ({ i, b }))
  )
  const one = [...land, ...inside].find((x) => x.i.kind === kind)
  if (!one) return null
  const { i, b } = one
  const p: Point = [i.x, i.y]
  return {
    building: b,
    at: b ? toSite(b, p) : p,
    rot: i.rot + (b?.rot ?? 0),
  }
}

/** Where the car is, or its charger. */
function carSpot(plan: HomePlan, devices: DeviceView[]): Point | null {
  const chargers = new Set(devices.filter(isCharger).map((d) => d.id))
  const on = (level: string | undefined, p: Point) => {
    const b = plan.buildings.find((x) => x.levels.some((l) => l.id === level))
    return b ? toSite(b, p) : p
  }
  const linked = linkedItems(plan).filter((x) => chargers.has(x.device_id))
  const car = linked.find((x) => x.item.kind === "car") ?? linked[0]
  if (car) return on(car.level, [car.item.x, car.item.y])
  const charger = plan.devices.find((p) => chargers.has(p.device_id))
  if (charger) return on(charger.level, [charger.x, charger.y])
  const own = linkedItems(plan).find((x) => x.item.kind === "car")
  if (own) return on(own.level, [own.item.x, own.item.y])
  return found(plan, "car")?.at ?? null
}

/** How far from the middle of the car its line stops. */
const CAR = 1.2

/** Up to the car, not under it: cut where the way comes near, its foot on the wall kept. */
function upTo(way: Place[], car: Point): Place[] {
  const all = [...way]
  const gap = (p: Place) => far([p[0], p[2]], car)
  while (all.length > 2 && gap(all.at(-2)!) <= CAR) all.pop()
  const [a, b] = [all.at(-2)!, all.at(-1)!]
  if (gap(a) <= CAR || gap(b) >= CAR) return all
  const [dx, dz] = [b[0] - a[0], b[2] - a[2]]
  const [fx, fz] = [a[0] - car[0], a[2] - car[1]]
  const [l, m] = [dx * dx + dz * dz, dx * fx + dz * fz]
  const k = (-m - Math.sqrt(m * m - l * (fx * fx + fz * fz - CAR * CAR))) / l
  return [...all.slice(0, -1), [a[0] + dx * k, b[1], a[2] + dz * k]]
}

type OnWall = { at: Point; out: Point; side: Point; d: number }

/** On an outside wall away from its doors and windows, with room beside it for the battery. */
function onWall(
  b: PlanBuilding,
  ways: Ways,
  near: Point,
  battery: boolean
): OnWall {
  const level = b.levels[b.ground]
  let best: OnWall | null = null
  for (const run of wallRuns(normalize(indoor(level)), level.openings)) {
    if (!run.out) continue
    const l = far(run.a, run.b)
    const u: Point = [(run.b[0] - run.a[0]) / l, (run.b[1] - run.a[1]) / l]
    const zero = run.ax === null ? 0 : run.a[run.ax]
    const free = (t: number, half: number) =>
      t - half > 0.1 &&
      t + half < l - 0.1 &&
      run.openings.every(
        (o) =>
          t + half < o.from - zero - 0.1 || t - half > o.from - zero + o.w + 0.1
      )
    for (let t = 0.4; t < l; t += 0.25) {
      const at = add(add(run.a, u, t), run.out, 0.11)
      if (
        !free(t, METER.half) ||
        ways.blocked(toSite(b, add(at, run.out, 0.5)))
      )
        continue
      const side = [1, -1].find((k) => free(t + k * BESIDE, 0.4))
      // Near, but not behind what is there.
      const d =
        Math.abs(far(toSite(b, at), near) - 4) +
        (battery && side === undefined ? 100 : 0)
      if (best && best.d <= d) continue
      const k = side ?? 1
      best = { at, out: run.out, side: [u[0] * k, u[1] * k], d }
    }
  }
  if (best) return best
  const { x1, y1 } = buildingBox(b)
  return { at: [x1 - 0.6, y1 + 0.11], out: [0, 1], side: [-1, 0], d: 0 }
}
/** From the meter to the battery put beside it. */
const BESIDE = 1.7

/** The panels on the slope that looks south the most, or in the middle of a flat roof. */
function onRoof(b: PlanBuilding, north: number) {
  const z = altitudes(b)
  const last = b.levels.at(-1)!
  const top = z.at(-1)! + last.h + 0.02
  const box = levelBox(last) ?? buildingBox(b)
  const c: Point = [(box.x0 + box.x1) / 2, (box.y0 + box.y1) / 2]
  const [w, d] = [box.x1 - box.x0, box.y1 - box.y0]
  // The roof of an imported floor is as its file draws it.
  if (last.model) {
    const [x, y] = toSite(b, c)
    return { at: [x, top + 1, y] as Place, over: [], box, top }
  }
  const [rad, south] = [Math.PI / 180, spin(north, [0, 1])]
  const sides: Point[] =
    b.roof === "flat"
      ? [
          [0, 1],
          [0, -1],
          [1, 0],
          [-1, 0],
        ]
      : w >= d
        ? [
            [0, 1],
            [0, -1],
          ]
        : [
            [1, 0],
            [-1, 0],
          ]
  const sunny = (p: Point) => {
    const [x, y] = spin(b.rot, p)
    return x * south[0] + y * south[1]
  }
  const side = sides.reduce((a, p) => (sunny(p) > sunny(a) ? p : a))
  const long = side[0] ? d : w
  const half = (side[0] ? w : d) / 2
  const flat = b.roof === "flat"
  const deep = flat ? half * 2 : half / Math.cos(SLOPE)
  const columns = Math.max(1, Math.min(6, Math.floor((long - 0.6) / 1.12)))
  const rows = Math.max(1, Math.min(2, Math.floor((deep - 0.4) / 1.8)))
  const q = flat ? 0 : half * 0.52
  const [x, y] = toSite(b, add(c, side, q))
  const h = flat
    ? top + 0.15 + rows * 0.24
    : top + (half - q) * Math.tan(SLOPE) + 0.1
  const at: Place = [x, h, y]
  const [rx, ry] = toSite(b, c)
  // The other slope is reached over the ridge.
  const over: Place[] = flat
    ? []
    : [[rx, top + half * Math.tan(SLOPE) + 0.2, ry]]
  const rot = b.rot - Math.atan2(side[0], side[1]) / rad
  const tilt = flat ? 0.26 : SLOPE
  return { at, over, side, box, top, panels: { at, rot, tilt, columns, rows } }
}

const EVERY_FLOW: ReadonlySet<FlowId> = new Set([
  "solar",
  "grid",
  "battery",
  "car",
])

/** For the file of the mobile app, which picks what is measured. No device is told. */
export const wholeEnergyLayout = (plan: HomePlan) =>
  energyLayout(plan, [], EVERY_FLOW)

/** Where each thing of the energy of the home is on its land, and the lines between them. */
export function energyLayout(
  plan: HomePlan,
  devices: DeviceView[],
  shown: ReadonlySet<FlowId>
): EnergyLayout | null {
  if (!plan.buildings.length) return null
  const { w, d } = plan.site
  const ways = new Ways(plan)
  const own = found(plan, "meter")
  const main = own?.building ?? plan.buildings[0]
  const car = shown.has("car") ? carSpot(plan, devices) : null
  const box = buildingBox(main)
  const standing = shown.has("battery") ? found(plan, "battery") : null
  const wall = onWall(
    main,
    ways,
    car ?? toSite(main, [box.x1, box.y1]),
    shown.has("battery") && !standing
  )
  const out = own ? spin(own.rot, [0, 1]) : spin(main.rot, wall.out)
  const side = own ? spin(own.rot, [1, 0]) : spin(main.rot, wall.side)
  const turned = (Math.atan2(-out[0], out[1]) * 180) / Math.PI
  const meter: Stood = {
    at: own?.at ?? toSite(main, wall.at),
    rot: own?.rot ?? turned,
    own: !!own,
  }
  const paths: EnergyLayout["paths"] = {}
  const labels: EnergyLayout["labels"] = {}
  const layout: EnergyLayout = { building: main.id, meter, paths, labels }
  const place = (p: Point, y: number): Place => [p[0], y, p[1]]
  /** On the meter, `k` to the side of the battery: no two lines end at the same point. */
  const port = (k: number, deep: number) =>
    add(add(meter.at, side, k), out, deep)
  /** Down from the meter, then on the ground. */
  const down = (k: number, to: Point, by = ways) => [
    place(port(k, 0.09), METER.low - 0.04),
    place(port(k, 0.12), GROUND),
    ...by.between(port(k, 0.5), to).map((p) => place(p, GROUND)),
  ]
  // On its other side, away from the other figures.
  const [hx, hy] = toSite(main, [box.x0, (box.y0 + box.y1) / 2])
  labels.home = [hx, 2.4, hy]
  labels.meter = place(port(0, 0.1), (METER.low + METER.high) / 2)

  if (shown.has("solar")) {
    const stood = found(plan, "solar_panels")
    const roof = onRoof(main, plan.site.north)
    if (stood) {
      paths.solar = down(0, stood.at).reverse()
      labels.solar = place(stood.at, 1.9)
    } else {
      // Where the roof is the nearest to the meter, a little past its edge.
      const { x0, x1, y0, y1 } = roof.box
      const m = fromSite(main, meter.at)
      const mid: Point = [(x0 + x1) / 2, (y0 + y1) / 2]
      const clamp = (v: number, lo: number, hi: number) =>
        Math.max(lo - 0.45, Math.min(hi + 0.45, v))
      const edge = toSite(main, [clamp(m[0], x0, x1), clamp(m[1], y0, y1)])
      const { side } = roof
      const sameSide =
        !side || (m[0] - mid[0]) * side[0] + (m[1] - mid[1]) * side[1] > 0.5
      const ground = main.levels[main.ground]
      paths.solar = [
        roof.at,
        ...(sameSide ? [] : roof.over),
        place(edge, roof.top),
        place(port(0, 0.5), ground.h + 0.1),
        place(port(0, 0.12), METER.high + 0.3),
        place(port(0, 0.09), METER.high + 0.04),
      ]
      layout.panels = roof.panels
      labels.solar = [roof.at[0], roof.at[1] + 0.9, roof.at[2]]
    }
  }
  if (shown.has("grid")) {
    const p = port(-0.14, 0.5)
    const edges: Point[] = [
      [p[0], d],
      [p[0], 0],
      [w, p[1]],
      [0, p[1]],
    ]
    edges.sort((a, b) => far(a, p) - far(b, p))
    const clear = new Ways(plan, car)
    const edge = edges.find((e) => clear.straight(p, e)) ?? edges[0]
    paths.grid = down(-0.14, edge, clear).reverse()
    labels.grid = place(edge, 0.7)
  }
  if (shown.has("battery")) {
    const at = standing?.at ?? add(meter.at, side, BESIDE)
    layout.battery = {
      at: standing ? at : add(at, out, 0.16),
      rot: standing?.rot ?? turned,
      own: !!standing,
    }
    paths.battery = standing
      ? down(0.14, at)
      : [
          place(port(METER.half + 0.06, 0.1), 0.95 + METER.half),
          place(port(BESIDE - 0.42, 0.1), 0.95 + METER.half),
          place(port(BESIDE - 0.42, 0.1), 1),
        ]
    labels.battery = place(layout.battery.at, 1.75)
  }
  if (car) {
    paths.car = upTo(down(0.14, car), car)
    labels.car = place(car, 2.6)
  }
  return layout
}
