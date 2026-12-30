import * as THREE from "three"
import { LAMPS, random, type Paint, type Painted } from "./paint"
import { aimOf, LOOK, TONE, type LiveLook } from "./looks"

/** The light a device gives in its room: where from, its colour, how long it is and where it goes. */
export type Lamp = {
  at: THREE.Vector3
  color: THREE.Color
  length: number
  /** None: all around. */
  dir?: THREE.Vector3
}

/** A device in the home: its model, and the parts its state changes. */
export type DeviceModel = {
  o: THREE.Group
  look: LiveLook["look"]
  glow: Painted[]
  /** Where its light goes, in its frame; none: all around. */
  dir?: THREE.Vector3
  led?: Painted
  screen?: Painted
  fire?: Painted[]
  /** The air it blows. */
  wind?: THREE.Points
  /** Moves its air, at a time in seconds. */
  step?: (t: number) => void
  /** The shutter over its opening. */
  slats?: { mesh: Painted; top: number; h: number }
}

export type ShutterFrame = { w: number; bottom: number; top: number }

const STEEL = "#26272a"
const CASE = "#f4f6ff"
const GLASS = { transparent: true, opacity: 0.22, roughness: 0.1 }
const SIDES = [-1, 1]

/** The fire and its flames: seen when the stove heats. */
function flames(p: Paint, m: DeviceModel, y: number, z: number, w: number) {
  m.led = p.box(m.o, [w, 0.03, 0.06], [0, y - 0.015, z], "#3a2a20")
  m.fire = [-0.36, -0.14, 0.1, 0.33].map((k, i) => {
    const h = [0.15, 0.24, 0.2, 0.13][i]
    const f = p.cylinder(m.o, [0, 0.045, h], [k * w, y, z], "#ff9a3c", {
      emissive: new THREE.Color("#ff7a1f"),
      emissiveIntensity: 0.45,
    })
    f.scale.z = 0.5
    f.castShadow = false
    return f
  })
}

/** A grille of an air duct, open between its blades; `h`: along `up`, from its middle. */
function grille(
  p: Paint,
  m: DeviceModel,
  [w, h]: [number, number],
  up: "y" | "z",
  blades: number
) {
  const bar = (w: number, h: number, x: number, at: number, color = CASE) =>
    up === "y"
      ? p.box(m.o, [w, h, 0.02], [x, at - h / 2, 0], color)
      : p.box(m.o, [w, 0.02, h], [x, -0.02, at], color)
  for (const i of SIDES) {
    bar(w, 0.02, 0, i * (h / 2 - 0.01))
    bar(0.02, h - 0.04, i * (w / 2 - 0.01), 0)
  }
  const free = h - 0.04
  for (let i = 0; i < blades; i++)
    bar(w - 0.04, 0.01, 0, ((i + 0.5) / blades - 0.5) * free, "#aab2c8")
  m.led = bar(w - 0.04, 0.012, 0, 0, "#88ccff")
}

/** `falls`: from the ceiling, how far each dot goes aside. */
function blow(
  p: Paint,
  m: DeviceModel,
  turned = 0,
  falls?: (i: number) => number
) {
  const n = 110
  const wide = m.look === "ac" ? 0.85 : 0.4
  const rnd = random(11)
  const seeds = Array.from({ length: n }, () => [
    (rnd() - 0.5) * wide,
    rnd(),
    0.8 + rnd() * 0.4,
  ])
  const at = new Float32Array(n * 3)
  const g = new THREE.BufferGeometry()
  g.setAttribute("position", new THREE.BufferAttribute(at, 3))
  m.wind = new THREE.Points(
    g,
    new THREE.PointsMaterial({
      size: 0.08,
      map: p.dot(),
      transparent: true,
      opacity: 0.8,
      depthWrite: false,
      blending: THREE.AdditiveBlending,
    })
  )
  m.wind.rotation.y = turned
  m.wind.frustumCulled = false
  m.wind.raycast = () => {}
  m.o.add(m.wind)
  m.step = (t) => {
    seeds.forEach(([x, start, speed], i) => {
      const k = (start + t * 0.28 * speed) % 1
      at[3 * i] = x * (1 + k * 0.5)
      const [out, far] = [k * k * 1.7, 0.15 + k * 1.7]
      at[3 * i + 1] = falls ? -far : -out
      at[3 * i + 2] = falls ? falls(i) * out : far
    })
    g.attributes.position.needsUpdate = true
  }
  m.step(0)
}

/**
 * The model of a look. `up`: from its place to the ceiling, for the flue of a stove; `frame`: the
 * opening a shutter closes; `aim`: where its air or its light goes.
 */
export function buildDevice(
  p: Paint,
  look: LiveLook["look"],
  up: number,
  frame?: ShutterFrame,
  aim?: string
): DeviceModel {
  const o = new THREE.Group()
  const m: DeviceModel = { o, look, glow: [] }
  const lit = (mesh: Painted) => m.glow.push(mesh)
  const to = aimOf(look, aim)
  const both = (i: number) => (i % 2 ? 1 : -1)
  const air = () => {
    if (to?.id === "down") blow(p, m, 0, (i) => both(i) * 0.2)
    else if (look === "ac_ceiling")
      blow(p, m, 0, to?.id === "front" ? () => 1 : both)
    else blow(p, m, { left: -1, right: 1 }[to?.id ?? ""] ?? 0)
  }
  if (LOOK.get(look)?.family === "light" && to?.ways.length)
    m.dir = new THREE.Vector3(...to.ways[0])
  switch (look) {
    case "ceiling":
      lit(p.cylinder(o, [0.22, 0.26, 0.07], [0, -0.05, 0], "#eef1fb"))
      break
    case "pendant": {
      const wire = Math.max(0.1, up - 0.15)
      p.cylinder(o, [0.012, 0.012, wire], [0, 0.15, 0], "#222b4d")
      lit(p.ball(o, 0.17, [0, 0, 0], "#eef1fb"))
      const ball = m.glow[0]
      ball.geometry.dispose()
      ball.geometry = new THREE.SphereGeometry(0.17, 24, 16)
      break
    }
    case "floor_lamp":
      p.cylinder(o, [0.16, 0.18, 0.04], [0, 0, 0], "#222b4d")
      p.cylinder(o, [0.015, 0.015, 1.4], [0, 0, 0], "#222b4d")
      lit(p.cylinder(o, [0.17, 0.25, 0.32], [0, 1.35, 0], "#eef1fb"))
      break
    case "table_lamp":
      p.cylinder(o, [0.07, 0.08, 0.16], [0, 0, 0], "#222b4d")
      lit(p.cylinder(o, [0.09, 0.14, 0.18], [0, 0.14, 0], "#eef1fb"))
      break
    case "strip":
      lit(p.box(o, [1.9, 0.03, 0.03], [0, 0, 0], "#eef1fb"))
      break
    case "wall_lamp":
      lit(p.box(o, [0.26, 0.2, 0.1], [0, 0, 0.02], "#eef1fb"))
      break
    case "garden_lamp":
      p.cylinder(o, [0.05, 0.05, 0.5], [0, 0, 0], "#222b4d")
      lit(p.cylinder(o, [0.075, 0.075, 0.12], [0, 0.5, 0], "#eef1fb"))
      break
    case "ac":
      p.box(o, [0.95, 0.3, 0.2], [0, 0, 0.06], CASE)
      m.led = p.box(o, [0.7, 0.02, 0.02], [0, 0.03, 0.165], "#88ccff")
      air()
      break
    case "ac_vent":
      grille(p, m, [0.4, 0.11], "y", 4)
      air()
      break
    case "ac_ceiling":
      grille(p, m, [0.3, 0.3], "z", 8)
      air()
      break
    case "radiator":
      p.box(o, [0.9, 0.55, 0.1], [0, 0, 0.03], CASE)
      m.led = p.box(o, [0.8, 0.02, 0.02], [0, 0.56, 0.06], "#ff8844")
      break
    case "towel_rail":
      p.box(o, [0.62, 1.4, 0.08], [0, 0, 0.03], CASE)
      m.led = p.box(o, [0.5, 0.02, 0.02], [0, 1.2, 0.08], "#ff8844")
      break
    case "stove": {
      p.box(o, [0.5, 0.04, 0.5], [0, 0, 0], STEEL)
      p.box(o, [0.52, 0.42, 0.5], [0, 0.04, 0], STEEL)
      p.box(o, [0.52, 0.18, 0.5], [0, 0.86, 0], STEEL)
      p.box(o, [0.52, 0.4, 0.3], [0, 0.46, -0.1], STEEL)
      for (const i of SIDES)
        p.box(o, [0.07, 0.4, 0.2], [i * 0.225, 0.46, 0.15], STEEL)
      p.box(o, [0.38, 0.4, 0.01], [0, 0.46, 0.06], "#d6cab0")
      flames(p, m, 0.48, 0.14, 0.28)
      p.box(
        o,
        [0.38, 0.4, 0.008],
        [0, 0.46, 0.236],
        "#1a1c1e",
        GLASS
      ).castShadow = false
      p.box(o, [0.56, 0.03, 0.54], [0, 1.04, 0], "#3a3c40")
      p.box(o, [0.014, 0.22, 0.02], [0.21, 0.55, 0.262], "#b0b2b6")
      const flue = Math.max(0.1, up - 1.08)
      p.cylinder(o, [0.05, 0.05, flue], [0, 1.06, -0.14], STEEL)
      break
    }
    case "stove_insert": {
      p.box(o, [0.824, 0.605, 0.4], [0, 0, -0.065], STEEL)
      p.box(o, [0.824, 0.116, 0.13], [0, 0, 0.2], STEEL)
      p.box(o, [0.824, 0.108, 0.13], [0, 0.497, 0.2], STEEL)
      for (const i of SIDES) {
        p.box(o, [0.101, 0.381, 0.13], [i * 0.3615, 0.116, 0.2], STEEL)
        p.box(o, [0.045, 0.471, 0.012], [i * 0.333, 0.071, 0.271], STEEL)
      }
      p.box(o, [0.62, 0.381, 0.01], [0, 0.116, 0.14], "#d6cab0")
      flames(p, m, 0.145, 0.2, 0.44)
      p.box(
        o,
        [0.62, 0.381, 0.008],
        [0, 0.116, 0.258],
        "#1a1c1e",
        GLASS
      ).castShadow = false
      for (const y of [0.071, 0.497])
        p.box(o, [0.711, 0.045, 0.012], [0, y, 0.271], STEEL)
      p.box(o, [0.28, 0.014, 0.014], [0, 0.055, 0.285], "#b0b2b6")
      p.box(o, [0.52, 0.025, 0.004], [0, 0.552, 0.267], "#0f1011")
      p.cylinder(o, [0.085, 0.085, 0.045], [0, 0.605, -0.1], STEEL)
      const flue = Math.max(0.1, up - 0.605)
      p.cylinder(o, [0.065, 0.065, flue], [0, 0.605, -0.1], STEEL)
      break
    }
    case "shutter": {
      const f = frame ?? { w: 1.2, bottom: 0.9, top: 2.15 }
      const h = f.top - f.bottom
      const mesh = p.box(o, [f.w, h, 0.06], [0, f.bottom, 0], "#77829f")
      m.slats = { mesh, top: f.top, h }
      break
    }
    case "tv":
      p.box(o, [1.5, 0.86, 0.05], [0, 0, 0], "#0a0d1a")
      m.screen = p.box(o, [1.42, 0.78, 0.01], [0, 0.04, 0.028], "#0a0d1a", {
        roughness: 0.3,
      })
      break
    case "speaker":
      p.cylinder(o, [0.09, 0.09, 0.22], [0, 0, 0], "#222b4d")
      lit(p.cylinder(o, [0.092, 0.092, 0.02], [0, 0.2, 0], "#5fd0c3"))
      break
    case "robot":
      p.cylinder(o, [0.18, 0.18, 0.09], [0, 0.02, 0], "#e6eaf6")
      lit(p.cylinder(o, [0.05, 0.05, 0.02], [0, 0.11, 0], "#5fd0c3"))
      break
    case "camera":
      p.box(o, [0.12, 0.12, 0.24], [0, 0, 0.1], CASE)
      break
    case "charger":
      p.box(o, [0.3, 0.5, 0.16], [0, 0, 0.04], CASE)
      m.led = p.box(o, [0.18, 0.03, 0.02], [0, 0.36, 0.125], "#55ff55")
      break
    case "leak":
      lit(p.cylinder(o, [0.07, 0.07, 0.03], [0, 0, 0], CASE))
      break
    case "smoke":
    case "vent":
      lit(p.cylinder(o, [0.08, 0.08, 0.05], [0, -0.05, 0], CASE))
      break
    case "thermostat":
      p.box(o, [0.12, 0.12, 0.03], [0, 0, 0.02], CASE)
      break
    case "cabinet":
      p.box(o, [0.4, 0.6, 0.16], [0, 0, 0.06], CASE)
      break
    case "sprinkler":
      p.cylinder(o, [0.06, 0.06, 0.12], [0, 0, 0], "#222b4d")
      break
    default:
      lit(p.box(o, [0.1, 0.1, 0.03], [0, 0, 0.02], CASE))
  }
  return m
}

const OFF = new THREE.Color(0)
const local = (m: DeviceModel, x: number, y: number, z: number) =>
  new THREE.Vector3(x, y, z).applyQuaternion(m.o.quaternion).add(m.o.position)

function shine(mesh: Painted | undefined, color: string | null, force: number) {
  if (!mesh) return
  mesh.material.emissive.copy(color ? new THREE.Color(color) : OFF)
  mesh.material.emissiveIntensity = color ? force : 0
}

/** Shows a state on its model. The light it gives, if it does. */
export function showState(m: DeviceModel, s: LiveLook): Lamp | null {
  if (m.slats) {
    const k = Math.max(0.03, 1 - s.position / 100)
    m.slats.mesh.scale.y = k
    m.slats.mesh.position.y = m.slats.top - (m.slats.h * k) / 2
    return null
  }
  if (s.family === "light") {
    const color = new THREE.Color(s.color)
    for (const g of m.glow) {
      g.material.emissive.copy(s.on ? color : OFF)
      g.material.emissiveIntensity = s.on ? 0.6 + s.bright / 60 : 0
    }
    if (!s.on) return null
    const up = { floor_lamp: 1.45, garden_lamp: 0.55 }[m.look as string]
    return {
      at: local(m, 0, up ?? -0.12, 0),
      color: color.multiplyScalar((s.bright / 100) * 1.5),
      length: m.look === "strip" ? 0.9 : 0,
      ...(m.dir && { dir: m.dir.clone().applyQuaternion(m.o.quaternion) }),
    }
  }
  for (const g of m.glow)
    shine(g, s.alert ? "#ff4d4d" : s.on ? "#5fd0c3" : null, 1.2)
  if (m.screen) {
    shine(m.screen, s.on ? "#4f7dff" : null, 1.3)
    if (!s.on) return null
    return {
      at: local(m, 0, 0.4, 0.5),
      color: new THREE.Color("#4f7dff").multiplyScalar(0.55),
      length: 0.5,
    }
  }
  const tone = TONE[s.mode]
  if (m.wind) {
    m.wind.visible = s.on
    ;(m.wind.material as THREE.PointsMaterial).color.set(tone)
  }
  if (m.fire) {
    shine(m.led, s.on ? "#ff6a1a" : null, 0.7)
    for (const f of m.fire) f.visible = s.on
    if (!s.on) return null
    return {
      at: local(m, 0, m.look === "stove" ? 0.62 : 0.3, 0.5),
      color: new THREE.Color("#ff8a3c").multiplyScalar(0.3),
      length: 0.15,
    }
  }
  if (m.led)
    shine(m.led, !s.on ? null : m.look === "charger" ? "#5be08a" : tone, 2)
  return null
}

export { LAMPS }
