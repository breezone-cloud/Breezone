import * as THREE from "three"
import type { EnergyLayout, FlowId, HomeEnergy, Place } from "@/lib/home-energy"
import { homeBattery, powerMeter, solarPanels } from "./furniture"
import type { RoomRecord } from "./house"
import { remove, type Paint, type Painted } from "./paint"

/** The colours of the energy, as light on the picture. */
export const ENERGY_TINT: Record<FlowId | "home", string> = {
  solar: "#ffc94d",
  grid: "#8fa6ff",
  battery: "#5be08a",
  car: "#5fd0c3",
  home: "#ff9a55",
}

/** Under this, nothing moves. */
const IDLE = 5
const DOT = 0.14

type Flow = {
  id: FlowId
  way: THREE.CurvePath<THREE.Vector3>
  length: number
  line: THREE.Mesh<THREE.TubeGeometry, THREE.MeshBasicMaterial>
  dots: THREE.InstancedMesh<THREE.SphereGeometry, THREE.MeshBasicMaterial>
  watts: number
  /** Where its first dot is, from 0 to 1. */
  at: number
}

const stand = (o: THREE.Object3D, [x, y]: [number, number], rot: number) => {
  // The land is a step under the floors.
  o.position.set(x, 0, y)
  o.rotation.y = (-rot * Math.PI) / 180
}

/** What stands on the land for the energy, but what is furniture already. */
export function energyThings(
  paint: Paint,
  { meter, battery, panels }: EnergyLayout
) {
  const put = (at: [number, number], rot: number, y = 0) => {
    const o = new THREE.Group()
    stand(o, at, rot)
    o.position.y = y
    return o
  }
  const things: Partial<Record<"meter" | "battery" | "panels", THREE.Group>> =
    {}
  let charge: Painted | null = null
  if (!meter.own) powerMeter(paint, (things.meter = put(meter.at, meter.rot)))
  if (battery && !battery.own) {
    things.battery = put(battery.at, battery.rot, -0.05)
    charge = homeBattery(paint, things.battery)
  }
  if (panels) {
    const [x, y, z] = panels.at
    things.panels = put([x, z], panels.rot, y)
    const slope = new THREE.Group()
    slope.rotation.x = panels.tilt
    things.panels.add(slope)
    solarPanels(paint, slope, panels.columns, panels.rows)
  }
  return { ...things, charge }
}

/** The energy on the land: its meter, its battery, its panels, and what goes from one to the other. */
export class EnergyLines {
  readonly g = new THREE.Group()
  readonly layout: EnergyLayout
  private readonly flows: Flow[] = []
  private readonly charge: Painted | null = null
  private readonly panels?: THREE.Group
  private last = 0

  constructor(paint: Paint, layout: EnergyLayout) {
    this.layout = layout
    const { charge, ...things } = energyThings(paint, layout)
    this.charge = charge
    this.panels = things.panels
    for (const o of Object.values(things)) if (o) this.g.add(o)
    for (const [id, places] of Object.entries(layout.paths))
      this.add(id as FlowId, places)
    this.g.traverse((m) => (m.raycast = () => {}))
  }

  /** The panels go with the roof they are on. */
  showRoofs(on: boolean) {
    if (this.panels) this.panels.visible = on
  }

  dispose() {
    for (const f of this.flows) f.dots.dispose()
    remove(this.g)
  }

  private add(id: FlowId, places: Place[]) {
    const points = places
      .map((p) => new THREE.Vector3(...p))
      .filter((p, i, all) => !i || p.distanceTo(all[i - 1]) > 0.02)
    if (points.length < 2) return
    const way = new THREE.CurvePath<THREE.Vector3>()
    points
      .slice(1)
      .forEach((p, i) => way.add(new THREE.LineCurve3(points[i], p)))
    const length = way.getLength()
    const color = ENERGY_TINT[id]
    const line = new THREE.Mesh(
      new THREE.TubeGeometry(way, Math.max(8, Math.round(length * 5)), 0.05, 6),
      new THREE.MeshBasicMaterial({
        color,
        transparent: true,
        depthWrite: false,
        toneMapped: false,
      })
    )
    const count = Math.max(1, Math.round(length / 1.5))
    const dots = new THREE.InstancedMesh(
      new THREE.SphereGeometry(DOT, 16, 12),
      new THREE.MeshBasicMaterial({ color, toneMapped: false }),
      count
    )
    dots.frustumCulled = false
    // Over the finished picture, in the styles that take their time.
    for (const m of [line, dots]) {
      m.layers.set(1)
      this.g.add(m)
    }
    this.flows.push({ id, way, length, line, dots, watts: 0, at: 0 })
  }

  /** The figures of now. */
  set({ power, soc }: HomeEnergy) {
    for (const f of this.flows) {
      const w = power[f.id] ?? 0
      f.watts = Math.abs(w) < IDLE ? 0 : w
      f.line.material.opacity = f.watts ? 0.6 : 0.2
      f.dots.visible = f.watts !== 0
    }
    if (this.charge) {
      this.charge.visible = soc !== null
      this.charge.scale.y = Math.max(0.03, (soc ?? 0) / 100)
      this.charge.position.y = 0.12 + 0.38 * this.charge.scale.y
    }
    this.place()
  }

  get moving() {
    return this.flows.some((f) => f.watts)
  }

  /** Brings the dots to a time in seconds. */
  step(t: number) {
    // After a pause, they go on from where they were.
    const dt = Math.min(0.1, Math.max(0, t - this.last))
    this.last = t
    for (const f of this.flows) {
      const speed = 0.5 + Math.min(2.2, Math.abs(f.watts) / 1800)
      f.at = (f.at + (dt * speed) / f.length) % 1
    }
    this.place()
  }

  private place() {
    const one = new THREE.Matrix4()
    for (const f of this.flows) {
      if (!f.watts) continue
      // They grow at one end and shrink at the other: none appears at once, or covers the meter.
      const fade = Math.min(0.6, f.length / 3)
      for (let i = 0; i < f.dots.count; i++) {
        const u = (i / f.dots.count + f.at) % 1
        const from = u * f.length
        const k = Math.min(1, from / fade, (f.length - from) / fade)
        one.makeScale(k, k, k)
        one.setPosition(f.way.getPointAt(f.watts < 0 ? 1 - u : u))
        f.dots.setMatrixAt(i, one)
      }
      f.dots.instanceMatrix.needsUpdate = true
    }
  }
}

const [LITTLE, MUCH] = [new THREE.Color("#ffc94d"), new THREE.Color("#ff5a2e")]

/** The floors of the rooms, warmer where more is used. */
export class RoomHeat {
  private meshes: THREE.Mesh[] = []

  dispose() {
    for (const m of this.meshes) remove(m)
    this.meshes = []
  }

  show(
    records: ReadonlyMap<string, RoomRecord>,
    use: ReadonlyMap<string, number>
  ) {
    this.dispose()
    const top = Math.max(...use.values(), 1)
    for (const [id, watts] of use) {
      const r = records.get(id)
      if (!r?.room || watts < 1) continue
      const shape = new THREE.Shape(
        r.room.poly.map(([x, y]) => new THREE.Vector2(x, -y))
      )
      const m = new THREE.Mesh(
        new THREE.ShapeGeometry(shape).rotateX(-Math.PI / 2),
        new THREE.MeshBasicMaterial({
          color: LITTLE.clone().lerp(MUCH, watts / top),
          transparent: true,
          opacity: 0.18 + 0.42 * Math.sqrt(watts / top),
          depthWrite: false,
          polygonOffset: true,
          polygonOffsetFactor: -2,
          polygonOffsetUnits: -2,
        })
      )
      m.position.y = r.room.out ? -0.14 : 0.03
      m.renderOrder = 2
      m.raycast = () => {}
      r.g.add(m)
      this.meshes.push(m)
    }
  }
}
