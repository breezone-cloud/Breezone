import * as THREE from "three"
import { random, remove, type Paint } from "./paint"

export type SkyKind = "clear" | "clouds" | "overcast" | "fog" | "rain" | "snow"

/** The weather shown on the home. */
export type SkyState = {
  kind: SkyKind
  /** Where the sun is, in degrees; none: where the style puts it. */
  sun: { azimuth: number; elevation: number } | null
}

/** What a WMO weather code shows. */
export function skyKind(code: number | null): SkyKind {
  const c = code ?? 0
  if (c === 0) return "clear"
  if (c <= 2) return "clouds"
  if (c === 3) return "overcast"
  if (c <= 48) return "fog"
  if (c === 85 || c === 86 || (c >= 71 && c <= 77)) return "snow"
  return "rain"
}

/** What is left of the sun and of the sky. */
export const DIM: Record<SkyKind, { sun: number; sky: number }> = {
  clear: { sun: 1, sky: 1 },
  clouds: { sun: 0.85, sky: 1.05 },
  overcast: { sun: 0.35, sky: 1.15 },
  fog: { sun: 0.15, sky: 1.25 },
  rain: { sun: 0.15, sky: 1.05 },
  snow: { sun: 0.3, sky: 1.35 },
}

/** So low, its shadows still show the home. */
const LOWEST = 8
const RAD = Math.PI / 180

/**
 * From where the sun shines, 1 away: `x` to the right of the plan, `z` to its front. `north`: where
 * the north is, clockwise from the back of what is seen. None once it is down.
 */
export function sunFrom(
  sun: NonNullable<SkyState["sun"]>,
  north: number
): [x: number, y: number, z: number] | null {
  if (sun.elevation <= -1) return null
  const up = Math.max(LOWEST, sun.elevation) * RAD
  const a = (sun.azimuth + north) * RAD
  return [Math.sin(a) * Math.cos(up), Math.sin(up), -Math.cos(a) * Math.cos(up)]
}

/**
 * The sun of a style, out of the weather: to the left of the eye, so that the side looked at is lit.
 * `around`: where the eye is around the home, in radians from its front.
 */
export function sunBeside(around: number): [x: number, y: number, z: number] {
  const a = around - 0.7
  return [Math.sin(a) * 15, 18, Math.cos(a) * 15]
}

/** Where it rains: around the middle, a hole where a home seen from inside stays dry. */
export type SkyRoom = {
  w: number
  d: number
  h: number
  dry: { w: number; d: number } | null
}

type Moving = (t: number) => void

/** The rain, the snow, and the shadows of the clouds. */
export class Sky {
  private g: THREE.Group | null = null
  private move: Moving | null = null
  private readonly scene: THREE.Scene
  private readonly paint: Paint
  private t = 0

  constructor(scene: THREE.Scene, paint: Paint) {
    this.scene = scene
    this.paint = paint
  }

  dispose() {
    remove(this.g)
    this.g = null
    this.move = null
  }

  get moving() {
    return !!this.move
  }

  step(t: number) {
    this.t = t
    this.move?.(t)
  }

  show(kind: SkyKind, night: boolean, sunny: boolean, room: SkyRoom) {
    this.dispose()
    const g = new THREE.Group()
    if (kind === "rain") this.move = this.rain(g, room)
    else if (kind === "snow") this.move = this.snow(g, room)
    // Only their shadow goes over the home; the finer pictures have no time for it.
    else if (kind === "clouds" && sunny && !night && !this.paint.style.still)
      this.move = this.clouds(g, room)
    if (!this.move) return
    this.g = g
    this.scene.add(g)
    this.move(this.t)
  }

  private seeds(count: number, { w, d, dry }: SkyRoom) {
    const rnd = random(7)
    const out: { x: number; z: number; from: number; speed: number }[] = []
    while (out.length < count) {
      const x = (rnd() - 0.5) * w
      const z = (rnd() - 0.5) * d
      const [from, speed] = [rnd(), 0.8 + rnd() * 0.5]
      if (dry && Math.abs(x) < dry.w / 2 && Math.abs(z) < dry.d / 2) continue
      out.push({ x, z, from, speed })
    }
    return out
  }

  private many(room: SkyRoom, by: number, most: number) {
    return Math.min(most, Math.round(room.w * room.d * by))
  }

  private rain(g: THREE.Group, room: SkyRoom): Moving {
    const seeds = this.seeds(this.many(room, 2.2, 1800), room)
    const at = new Float32Array(seeds.length * 6)
    const geometry = new THREE.BufferGeometry()
    geometry.setAttribute("position", new THREE.BufferAttribute(at, 3))
    const m = new THREE.LineSegments(
      geometry,
      new THREE.LineBasicMaterial({
        color: "#a9c4ea",
        transparent: true,
        opacity: 0.5,
        depthWrite: false,
        fog: false,
      })
    )
    this.over(g, m)
    return (t) => {
      seeds.forEach(({ x, z, from, speed }, i) => {
        const y = room.h * (1 - ((from + t * 1.1 * speed) % 1)) - 0.2
        at.set([x, y, z, x - 0.03, y + 0.45, z], i * 6)
      })
      geometry.attributes.position.needsUpdate = true
    }
  }

  private snow(g: THREE.Group, room: SkyRoom): Moving {
    const seeds = this.seeds(this.many(room, 1.6, 1300), room)
    const at = new Float32Array(seeds.length * 3)
    const geometry = new THREE.BufferGeometry()
    geometry.setAttribute("position", new THREE.BufferAttribute(at, 3))
    const m = new THREE.Points(
      geometry,
      new THREE.PointsMaterial({
        size: room.dry ? 0.12 : 0.2,
        map: this.paint.dot(),
        transparent: true,
        opacity: 0.95,
        depthWrite: false,
        fog: false,
      })
    )
    this.over(g, m)
    return (t) => {
      seeds.forEach(({ x, z, from, speed }, i) => {
        at[3 * i] = x + Math.sin(t * 0.7 + from * 20) * 0.35
        at[3 * i + 1] = room.h * (1 - ((from + t * 0.09 * speed) % 1)) - 0.2
        at[3 * i + 2] = z + Math.cos(t * 0.5 + from * 30) * 0.3
      })
      geometry.attributes.position.needsUpdate = true
    }
  }

  private over(g: THREE.Group, m: THREE.Object3D) {
    m.frustumCulled = false
    m.raycast = () => {}
    m.layers.set(1)
    g.add(m)
  }

  private clouds(g: THREE.Group, room: SkyRoom): Moving {
    const rnd = random(5)
    const unseen = new THREE.MeshBasicMaterial({
      colorWrite: false,
      depthWrite: false,
    })
    const n = Math.max(2, Math.round(room.d / 7))
    const all = Array.from({ length: n }, (_, i) => {
      const o = new THREE.Group()
      for (let j = 0; j < 6; j++) {
        const m = new THREE.Mesh(
          new THREE.SphereGeometry(1.4 + rnd() * 1.6, 14, 10),
          unseen
        )
        m.scale.y = 0.3
        m.position.set((rnd() - 0.5) * 7, 0, (rnd() - 0.5) * 3.4)
        m.castShadow = true
        m.raycast = () => {}
        o.add(m)
      }
      g.add(o)
      return { o, z: (i - (n - 1) / 2) * 7, from: rnd() }
    })
    return (t) => {
      for (const { o, z, from } of all) {
        const k = (from + t * 0.014) % 1
        o.position.set((k - 0.5) * (room.w + 24), 13, z)
      }
    }
  }
}

const SNOW = new THREE.Color("#f1f4fa")

/** What is outside turns white under the snow, darker under the rain. */
export function wet(o: THREE.Object3D, kind: SkyKind | null) {
  o.traverse((x) => {
    const m = (x as THREE.Mesh).material as
      (THREE.Material & { color?: THREE.Color }) | undefined
    if (!m || Array.isArray(m) || !m.color) return
    if (m.transparent && !m.userData.ground) return
    if (!(x as THREE.Mesh).isMesh || m.userData.shared) return
    m.userData.dry ??= m.color.clone()
    m.color.copy(m.userData.dry as THREE.Color)
    const snow = m.userData.snow as { value: number } | undefined
    if (snow) snow.value = kind === "snow" ? 1 : 0
    else if (kind === "snow") m.color.lerp(SNOW, 0.8)
    if (kind === "rain") m.color.multiplyScalar(0.72)
  })
}
