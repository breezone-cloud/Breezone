import * as THREE from "three"
import type { Style } from "./styles"

/** A lamp lit in the view: in the frame of its floor. */
export type LitLamp = {
  g: THREE.Object3D
  at: THREE.Vector3
  color: THREE.Color
  length: number
  dir?: THREE.Vector3
}

/** What a picture is made from. */
export type Shot = {
  camera: THREE.PerspectiveCamera
  sun: THREE.DirectionalLight
  sky: THREE.HemisphereLight
  lamps: LitLamp[]
  night: boolean
  /** Tells two views apart (the walls taken down…). */
  key: string
  /** Shows the walls that stop the light of the lamps, or hides them. */
  block: (on: boolean) => void
}

/** A round: the sky and the sun, then each lamp. This many make the picture. */
const ROUNDS = 36
/** How many before the new picture takes the place of the one of the last move. */
const HOLD = 8
const FADE_MS = 350
const UP = new THREE.Vector3(0, 1, 0)

/** Numbers spread evenly over [0, 1[ (Halton). */
function spread(i: number, base: number) {
  let f = 1
  let x = 0
  while (i) {
    f /= base
    x += f * (i % base)
    i = Math.floor(i / base)
  }
  return x
}

type Uniforms = Record<string, THREE.IUniform>

function quad(
  fragment: string,
  uniforms: Uniforms,
  options: THREE.ShaderMaterialParameters
) {
  const scene = new THREE.Scene()
  const material = new THREE.ShaderMaterial({
    uniforms: { t: { value: null }, k: { value: 1 }, ...uniforms },
    vertexShader:
      "varying vec2 v; void main(){ v = uv; gl_Position = vec4(position.xy,0.,1.); }",
    fragmentShader: `varying vec2 v; uniform sampler2D t; uniform float k; ${fragment}`,
    depthTest: false,
    depthWrite: false,
    ...options,
  })
  const mesh = new THREE.Mesh(new THREE.PlaneGeometry(2, 2), material)
  mesh.frustumCulled = false
  scene.add(mesh)
  return {
    scene,
    u: material.uniforms,
    dispose: () => {
      mesh.geometry.dispose()
      material.dispose()
    },
  }
}

/**
 * Pictures with soft shadows: the mean of many, each lit from another point of the sky, of the sun
 * and of the lamps. Nothing unfinished shows: while the view moves, a whole round at each picture;
 * once it is still, the finer picture fades over the last one.
 */
export class SoftLight {
  private readonly scene: THREE.Scene
  private readonly r: THREE.WebGLRenderer
  private readonly style: NonNullable<Style["still"]>
  private readonly shot: THREE.WebGLRenderTarget
  private readonly sum = SoftLight.target()
  /** The picture of the last move, the finer one, and what mixes them. */
  private old = SoftLight.target()
  private readonly next = SoftLight.target()
  private spare = SoftLight.target()
  private readonly add = quad(
    "uniform float w; void main(){ vec4 c = texture2D(t,v); gl_FragColor = vec4(min(c.rgb,vec3(14.)),c.a*k)*w; }",
    { w: { value: 1 } },
    {
      blending: THREE.CustomBlending,
      blendSrc: THREE.OneFactor,
      blendDst: THREE.OneFactor,
      blendSrcAlpha: THREE.OneFactor,
      blendDstAlpha: THREE.OneFactor,
      toneMapped: false,
    }
  )
  private readonly out = quad(
    "uniform sampler2D t2; uniform float f; void main(){ vec4 c = mix(texture2D(t,v),texture2D(t2,v),f)*k; float a = clamp(c.a,0.,1.); gl_FragColor = vec4(max(c.rgb,vec3(0.))/max(a,.001),a);\n#include <tonemapping_fragment>\n#include <colorspace_fragment>\ngl_FragColor.rgb *= a; }",
    { t2: { value: null }, f: { value: 0 } },
    { blending: THREE.NoBlending }
  )
  private readonly flat = new THREE.Camera()
  private readonly skyLight: THREE.DirectionalLight
  private readonly lampLight: THREE.PointLight
  /** Around a lamp that shines one way: only its shadow is drawn. */
  private readonly shade = new THREE.Mesh(
    // Open at the top, 62° around.
    new THREE.SphereGeometry(0.1, 32, 16, 0, Math.PI * 2, 1.08),
    new THREE.MeshBasicMaterial({
      colorWrite: false,
      depthWrite: false,
      side: THREE.DoubleSide,
    })
  )
  /** Those of the moves keep their shadows from a picture to the next. */
  private readonly skies: THREE.DirectionalLight[]
  private readonly bulbs: THREE.PointLight[] = []
  private readonly was = new THREE.Matrix4()
  private key = ""
  private fresh = true
  private dirty = true
  private sunMoved = false
  private readonly sunWas = new THREE.Vector3()
  private last = 0
  private rounds = 0
  private pass = 0
  private fadeFrom = 0
  private mix = 0

  constructor(
    r: THREE.WebGLRenderer,
    scene: THREE.Scene,
    style: NonNullable<Style["still"]>
  ) {
    this.r = r
    this.scene = scene
    this.style = style
    this.shot = new THREE.WebGLRenderTarget(4, 4, {
      type: THREE.HalfFloatType,
      samples: 4,
    })
    this.skyLight = this.newSky()
    this.lampLight = this.newLamp()
    this.skies = [0, 1, 2].map(() => this.newSky())
    this.shade.castShadow = true
    this.shade.visible = false
    this.shade.raycast = () => {}
    this.scene.add(this.shade)
  }

  private static target() {
    return new THREE.WebGLRenderTarget(4, 4, {
      type: THREE.HalfFloatType,
      depthBuffer: false,
    })
  }

  private get targets() {
    return [this.shot, this.sum, this.old, this.next, this.spare]
  }

  dispose() {
    for (const t of this.targets) t.dispose()
    this.add.dispose()
    this.out.dispose()
    this.shade.removeFromParent()
    this.shade.geometry.dispose()
    this.shade.material.dispose()
    const lights = [this.skyLight, this.lampLight, ...this.skies, ...this.bulbs]
    for (const l of lights) {
      l.removeFromParent()
      l.dispose()
    }
  }

  private newSky() {
    const l = new THREE.DirectionalLight("#fff", 1)
    l.castShadow = true
    l.shadow.mapSize.set(1024, 1024)
    l.shadow.bias = -0.001
    l.shadow.normalBias = 0.04
    l.visible = false
    this.scene.add(l, l.target)
    return l
  }

  private newLamp() {
    const l = new THREE.PointLight("#fff", 1, 0, 2)
    l.castShadow = true
    l.shadow.mapSize.set(512, 512)
    l.shadow.camera.near = 0.04
    l.shadow.camera.far = 30
    l.shadow.bias = -0.003
    l.shadow.normalBias = 0.03
    l.visible = false
    this.scene.add(l)
    return l
  }

  /** The view moved, or what it shows changed (`dirty`): the picture starts again. */
  restart(dirty: boolean) {
    this.fresh = true
    this.dirty ||= dirty
  }

  /** The picture is as fine as it gets. */
  get done() {
    return !this.fresh && this.rounds >= ROUNDS && this.mix >= 1
  }

  /** Draws the picture of now, finer by `steps` passes. `true` while it can get finer. */
  draw(s: Shot, steps: number): boolean {
    const { r, scene, style } = this
    const { camera, sun, sky, lamps } = s
    const n = s.night ? 1 : 0
    const now = performance.now()
    const size = r.getDrawingBufferSize(new THREE.Vector2())
    const resized = this.shot.width !== size.x || this.shot.height !== size.y
    if (resized) for (const t of this.targets) t.setSize(size.x, size.y)
    const reflections = scene.environmentIntensity
    const sunAt = sun.position.clone()
    if (!sunAt.equals(this.sunWas)) this.sunMoved = true
    this.sunWas.copy(sunAt)
    const area = sun.shadow.camera
    for (const l of [this.skyLight, ...this.skies]) {
      const c = l.shadow.camera
      if (c.right !== area.right) {
        const { left, right, top, bottom } = area
        Object.assign(c, { left, right, top, bottom, far: 110 })
        c.updateProjectionMatrix()
      }
      l.color.copy(sky.color)
    }
    r.shadowMap.autoUpdate = true

    const pass = (
      lamp: THREE.PointLight | null,
      from: THREE.DirectionalLight | null,
      alpha: number,
      weight: number,
      first = false
    ) => {
      sky.visible = sun.visible = !lamp
      const on = lamp ?? from!
      on.visible = true
      scene.environmentIntensity = lamp ? 0 : reflections
      s.block(!!lamp)
      r.setRenderTarget(this.shot)
      r.clear()
      r.render(scene, camera)
      on.visible = false
      this.add.u.t.value = this.shot.texture
      this.add.u.k.value = alpha
      this.add.u.w.value = weight
      r.setRenderTarget(this.sum)
      r.autoClear = false
      if (first) r.clear()
      r.render(this.add.scene, this.flat)
      r.autoClear = true
    }
    const mixTo = (
      to: THREE.WebGLRenderTarget | null,
      a: THREE.WebGLRenderTarget,
      b: THREE.WebGLRenderTarget,
      f: number,
      k: number
    ) => {
      const { u } = this.out
      u.t.value = a.texture
      u.t2.value = b.texture
      u.f.value = f
      u.k.value = k
      r.setRenderTarget(to)
      r.render(this.out.scene, this.flat)
    }
    const skyFrom = (l: THREE.DirectionalLight, u: number, around: number) => {
      const up = 0.06 + 0.94 * u
      const side = Math.sqrt(1 - up * up)
      l.position.set(
        side * Math.cos(around) * 45,
        up * 45,
        side * Math.sin(around) * 45
      )
      l.intensity = style.sky[n]
    }
    const hang = (l: THREE.PointLight, i: number, lamp: LitLamp) => {
      l.position.copy(lamp.at)
      if (i) {
        const long = lamp.length ? lamp.length * 2 : 0.16
        l.position.x += (spread(i, 11) - 0.5) * long
        l.position.y += (spread(i, 13) - 0.5) * 0.1
        l.position.z += (spread(i, 17) - 0.5) * (lamp.length ? 0.06 : 0.16)
      }
      lamp.g.localToWorld(l.position)
      l.color.copy(lamp.color)
      l.intensity = style.lamp[n]
      this.shade.visible = !!lamp.dir
      if (!lamp.dir) return
      this.shade.position.copy(l.position)
      this.shade.quaternion.setFromUnitVectors(
        UP,
        lamp.dir
          .clone()
          .applyQuaternion(lamp.g.getWorldQuaternion(new THREE.Quaternion()))
      )
    }
    // What shines by itself is counted at each pass: this one, without a lamp, takes the rest off.
    const dark = () => {
      this.shade.visible = false
      if (lamps.length === 1) return
      const l = this.lampLight
      l.intensity = 0
      l.shadow.autoUpdate = false
      pass(l, null, 0, 1 - lamps.length)
      l.shadow.autoUpdate = true
    }

    camera.updateMatrixWorld()
    const key = `${s.key}|${lamps.length}|${camera.projectionMatrix.elements}`
    if (this.fresh) {
      this.fresh = false
      const moved = !this.was.equals(camera.matrixWorld) || key !== this.key
      if (resized || moved || now - this.last < 150) {
        const again = this.dirty || key !== this.key
        this.dirty = false
        const shadows = (
          l: THREE.DirectionalLight | THREE.PointLight,
          on: boolean
        ) => {
          l.shadow.autoUpdate = false
          l.shadow.needsUpdate = on || !l.shadow.map
        }
        shadows(sun, again || this.sunMoved)
        this.sunMoved = false
        while (this.bulbs.length < lamps.length) this.bulbs.push(this.newLamp())
        this.skies.forEach((l, i) => {
          skyFrom(l, [0.75, 0.5, 0.3][i], i * 2.09 + 0.6)
          shadows(l, again)
          pass(null, l, 1, 1 / this.skies.length, !i)
        })
        lamps.forEach((lamp, i) => {
          hang(this.bulbs[i], 0, lamp)
          shadows(this.bulbs[i], again)
          pass(this.bulbs[i], null, 0, 1)
        })
        dark()
        sun.shadow.autoUpdate = true
        mixTo(this.old, this.sum, this.sum, 0, 1)
      } else {
        mixTo(this.spare, this.old, this.next, this.mix, 1)
        ;[this.old, this.spare] = [this.spare, this.old]
      }
      this.was.copy(camera.matrixWorld)
      this.key = key
      this.last = now
      this.rounds = this.pass = this.fadeFrom = this.mix = 0
      if (steps < 1000) steps = 0
    }
    for (; steps > 0 && this.rounds < ROUNDS; steps--) {
      const i = this.rounds + 1
      const step = this.pass++
      camera.setViewOffset(
        size.x,
        size.y,
        spread(i, 2) - 0.5,
        spread(i, 3) - 0.5,
        size.x,
        size.y
      )
      if (step < 2) {
        const g = this.rounds * 2 + step + 1
        skyFrom(this.skyLight, spread(g, 2), spread(g, 3) * Math.PI * 2)
        const around = spread(g, 7) * Math.PI * 2
        const wide = Math.sqrt(spread(g, 5)) * 1.1
        sun.position.copy(sunAt)
        sun.position.x += Math.cos(around) * wide
        sun.position.z += Math.sin(around) * wide
        this.sunMoved = true
        pass(null, this.skyLight, 1, 0.5, !this.rounds && !step)
      } else if (step < 2 + lamps.length) {
        hang(this.lampLight, i, lamps[step - 2])
        pass(this.lampLight, null, 0, 1)
      }
      if (step >= 1 + lamps.length) {
        dark()
        this.pass = 0
        this.rounds++
        mixTo(this.next, this.sum, this.sum, 0, 1 / this.rounds)
        if (this.rounds >= HOLD) this.fadeFrom ||= now
      }
    }
    if (this.fadeFrom && this.mix < 1) {
      const f = Math.min(1, (now - this.fadeFrom) / FADE_MS)
      this.mix = f * f * (3 - 2 * f)
    }
    camera.clearViewOffset()
    sun.position.copy(sunAt)
    scene.environmentIntensity = reflections
    sky.visible = sun.visible = true
    s.block(false)
    this.shade.visible = false
    mixTo(null, this.old, this.next, this.mix, 1)
    return this.rounds < ROUNDS || this.mix < 1
  }

  /** The finished picture at once. */
  finish(s: Shot) {
    this.draw(s, 0)
    while (this.rounds < ROUNDS) this.draw(s, 1000)
    this.mix = 1
    this.draw(s, 0)
  }
}
