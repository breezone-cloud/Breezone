import * as THREE from "three"
import { RoundedBoxGeometry } from "three/addons/geometries/RoundedBoxGeometry.js"
import { MATTER, type Matter, type Style } from "./styles"

/** The lamps of a room, as the shaders of its surfaces read them. */
export const LAMPS = 6
export type LampUniforms = {
  pos: { value: THREE.Vector3[] }
  col: { value: THREE.Color[] }
  /** Where each one shines; nothing: all around. */
  dir: { value: THREE.Vector3[] }
  cut: { value: number }
  warm: { value: number }
  /** From the world to the frame of the floor. */
  inv: { value: THREE.Matrix4 }
  /** The room when it is a rectangle: its corners get darker. */
  box: { value: THREE.Vector4 }
}

export const lampUniforms = (warm: { value: number }): LampUniforms => ({
  pos: {
    value: Array.from({ length: LAMPS }, () => new THREE.Vector3(0, -99, 0)),
  },
  col: { value: Array.from({ length: LAMPS }, () => new THREE.Color(0)) },
  dir: { value: Array.from({ length: LAMPS }, () => new THREE.Vector3()) },
  cut: { value: 1e6 },
  warm,
  inv: { value: new THREE.Matrix4() },
  box: { value: new THREE.Vector4() },
})

const DARK = lampUniforms({ value: 0 })

/** What is out of the beam of a lamp gets little of its light. `d`: from there to the lamp. */
const BEAM_GLSL =
  "float beam(vec3 dir, vec3 d){ return dot(dir,dir)<.5 ? 1. : mix(.08,1.,smoothstep(.2,.65,dot(-normalize(d),dir))); }"

/** How the shader draws each matter. */
const GRAIN: Partial<Record<Matter, number>> = {
  planks: 1,
  deck: 1,
  tile: 2,
  grass: 3,
  wood: 4,
  dark: 4,
  fabric: 5,
  rug: 5,
  leather: 5,
  chair: 5,
  linen: 5,
  roof: 6,
  leaf: 7,
  path: 8,
  concrete: 8,
  slab: 8,
  stone: 8,
  wall: 9,
}
const ROUGHNESS: Partial<Record<Matter, number>> = {
  tile: 0.35,
  stone: 0.3,
  white: 0.45,
  planks: 0.55,
  wood: 0.6,
}

const GRAIN_GLSL = `
float h2(vec2 p){ return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453); }
float n2(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.-2.*f); return mix(mix(h2(i),h2(i+vec2(1.,0.)),f.x),mix(h2(i+vec2(0.,1.)),h2(i+1.),f.x),f.y); }
float fb(vec2 p){ return n2(p)*.5+n2(p*2.1)*.3+n2(p*4.3)*.2; }
vec3 matter(vec3 c, vec3 p, vec3 n){
  vec3 a=abs(n); vec2 u = a.y>a.x&&a.y>a.z ? p.xz : a.x>a.z ? p.zy : p.xy;
#if GRAIN==1
  float r=floor(u.y/.15), o=h2(vec2(r,3.))*1.7, b=floor((u.x+o)/1.5); float t=h2(vec2(r,b));
  float g=fb(vec2(u.x*1.6+t*9.,u.y*34.)); c*=.72+.34*t+.26*(g-.5); c=mix(c,c*vec3(1.08,.96,.82),h2(vec2(b,r+5.)));
  vec2 e=vec2(fract((u.x+o)/1.5)*1.5,fract(u.y/.15)*.15); c*=1.-.5*(1.-smoothstep(.002,.008,min(min(e.x,1.5-e.x),min(e.y,.15-e.y))));
#elif GRAIN==2
  vec2 q=u/.6, i=floor(q), f=fract(q); c*=.93+.1*h2(i)+.08*(fb(u*5.+i*3.)-.5); float e=min(min(f.x,1.-f.x),min(f.y,1.-f.y)); c*=mix(.72,1.,smoothstep(.006,.018,e));
#elif GRAIN==3
  c*=.78+.32*fb(u*1.3)+.42*(fb(u*17.)-.4); c=mix(c,c*vec3(1.18,1.05,.7),fb(u*.6)*.5);
#elif GRAIN==4
  vec2 w=vec2(p.x+p.z*.35,p.y+p.z)*vec2(1.7,24.); c*=.84+.36*fb(w);
#elif GRAIN==5
  c*=.9+.2*n2(u*90.)+.1*(fb(u*7.)-.5);
#elif GRAIN==6
  vec2 q=vec2(p.x/.24,p.z/.3); float r=floor(q.y); q.x+=mod(r,2.)*.5; vec2 f=fract(q); c*=(.78+.3*h2(vec2(floor(q.x),r)))*(.7+.45*smoothstep(0.,.5,f.y))*(.82+.2*sin(f.x*3.14159));
#elif GRAIN==7
  c*=.62+.75*fb(u*9.+p.y*3.);
#elif GRAIN==8
  c*=.88+.24*fb(u*6.);
#elif GRAIN==9
  c*=.97+.06*fb(u*8.);
#endif
  return c;
}`

/** Draws the matter on the surface, and adds the light of the lamps of its room. */
function drawMatter(m: THREE.MeshStandardMaterial, grain: number) {
  m.defines = { ...m.defines, GRAIN: grain }
  m.customProgramCacheKey = () => `matter${grain}`
  // 1 under the snow: what looks up is white.
  const snow = { value: 0 }
  m.userData.snow = snow
  m.onBeforeCompile = (s) => {
    const lamps = (m.userData.lamps as LampUniforms | undefined) ?? DARK
    for (const [k, u] of Object.entries(lamps)) s.uniforms[`u_${k}`] = u
    s.uniforms.u_snow = snow
    s.vertexShader = s.vertexShader
      .replace(
        "#include <common>",
        "#include <common>\nuniform mat4 u_inv; varying vec3 vG; varying vec3 vH;"
      )
      .replace(
        "#include <begin_vertex>",
        "#include <begin_vertex>\nmat4 q4 = u_inv*modelMatrix; vG = (q4*vec4(position,1.)).xyz; vH = normalize(mat3(q4)*normal);"
      )
    s.fragmentShader = s.fragmentShader
      .replace(
        "#include <common>",
        `#include <common>\nuniform vec3 u_pos[${LAMPS}]; uniform vec3 u_col[${LAMPS}]; uniform vec3 u_dir[${LAMPS}]; uniform vec4 u_box; uniform float u_warm; uniform float u_cut; uniform float u_snow; varying vec3 vG; varying vec3 vH;${GRAIN_GLSL}${BEAM_GLSL}`
      )
      .replace(
        "#include <color_fragment>",
        "#include <color_fragment>\ndiffuseColor.rgb = matter(diffuseColor.rgb, vG, vH);\nif(u_snow>0.) diffuseColor.rgb = mix(diffuseColor.rgb, vec3(.88,.91,.96)*(.92+.12*fb(vG.xz*3.)), u_snow*smoothstep(.15,.55,vH.y));\nif(u_box.z>u_box.x && vG.y<.02 && vH.y>.5){ float e=min(min(vG.x-u_box.x,u_box.z-vG.x),min(vG.z-u_box.y,u_box.w-vG.z)); diffuseColor.rgb *= mix(.5,1.,smoothstep(0.,.7,e)); }"
      )
      .replace(
        "#include <emissivemap_fragment>",
        `#include <emissivemap_fragment>\nvec3 lamp=vec3(0.); for(int i=0;i<${LAMPS};i++){ vec3 d=u_pos[i]-vG; float q=dot(d,d); lamp += u_col[i]*(.3+.7*max(0.,dot(normalize(d),vH)))/(.45+q*.5)*max(0.,1.-q/u_cut)*beam(u_dir[i],d); } totalEmissiveRadiance += diffuseColor.rgb*lamp*u_warm;`
      )
  }
}

/** The halo of the lamps on the floor and the walls of their room. */
export const haloMaterial = (lamps: LampUniforms) =>
  new THREE.ShaderMaterial({
    vertexShader:
      "varying vec3 w; void main(){ w = position; gl_Position = projectionMatrix*modelViewMatrix*vec4(position,1.); }",
    fragmentShader: `varying vec3 w; uniform vec3 pos[${LAMPS}]; uniform vec3 col[${LAMPS}]; uniform vec3 dir[${LAMPS}]; uniform float gain; uniform float cut; ${BEAM_GLSL}
void main(){ vec3 c = vec3(0.); for(int i=0;i<${LAMPS};i++){ vec3 d = pos[i]-w; float q = dot(d,d); c += col[i]/(1.+q*.42)*max(0.,1.-q/cut)*beam(dir[i],d); } gl_FragColor = vec4(c*gain, 1.); }`,
    transparent: true,
    depthWrite: false,
    blending: THREE.AdditiveBlending,
    uniforms: {
      pos: lamps.pos,
      col: lamps.col,
      dir: lamps.dir,
      cut: lamps.cut,
      gain: { value: 0.5 },
    },
  })

type MaterialOptions = THREE.MeshStandardMaterialParameters
export type PaintedMaterial =
  THREE.MeshStandardMaterial | THREE.MeshToonMaterial
export type Painted = THREE.Mesh<THREE.BufferGeometry, PaintedMaterial>

/** Always the same numbers from the same seed: a tree keeps its leaves. */
export function random(seed: number) {
  let q = Math.max(1, Math.round(seed) % 2147483647)
  return () => (q = (q * 16807) % 2147483647) / 2147483647
}

/** Makes the shapes of the home in a style. */
export class Paint {
  readonly style: Style
  private toon?: THREE.DataTexture
  private spot?: THREE.CanvasTexture
  private leaf?: THREE.PlaneGeometry
  private wood?: THREE.CanvasTexture

  constructor(style: Style) {
    this.style = style
  }

  dispose() {
    this.toon?.dispose()
    this.spot?.dispose()
    this.leaf?.dispose()
    this.wood?.dispose()
  }

  /** The models of the photo have more details. */
  get fine() {
    return this.style.id === "photo"
  }

  private steps() {
    if (!this.toon) {
      const data = new Uint8Array([130, 205, 255])
      this.toon = new THREE.DataTexture(data, 3, 1, THREE.RedFormat)
      this.toon.minFilter = this.toon.magFilter = THREE.NearestFilter
      this.toon.needsUpdate = true
    }
    return this.toon
  }

  color(color: string) {
    const { palette, grey } = this.style
    const matter = MATTER.get(color)
    const own = matter && palette?.[matter]
    if (own) return own
    if (!grey) return color
    const c = new THREE.Color(color)
    const g = 0.35 + (0.6 * (c.r + c.g + c.b)) / 3
    c.lerp(new THREE.Color(g, g * 0.98, g * 0.95), grey)
    return `#${c.getHexString()}`
  }

  material(color: string, options: MaterialOptions = {}): PaintedMaterial {
    const { style } = this
    const matter = MATTER.get(color)
    if (style.id === "soft")
      return new THREE.MeshStandardMaterial({
        color,
        roughness: 0.85,
        ...options,
      })
    if (style.wire) {
      const m = new THREE.MeshStandardMaterial({
        color: "#fff",
        roughness: 1,
        ...options,
        polygonOffset: true,
        polygonOffsetFactor: 1,
        polygonOffsetUnits: 1,
      })
      m.userData = { drawn: true, paper: !options.transparent }
      return m
    }
    const smooth = { ...options }
    delete smooth.flatShading
    let m: PaintedMaterial
    if (style.id === "drawing") {
      delete smooth.roughness
      delete smooth.metalness
      m = new THREE.MeshToonMaterial({
        color: this.color(color),
        gradientMap: this.steps(),
        ...smooth,
      })
    } else {
      m = new THREE.MeshStandardMaterial({
        color: this.color(color),
        roughness: (matter && ROUGHNESS[matter]) ?? 0.92,
        ...smooth,
      })
      if (style.lush && !options.transparent)
        drawMatter(m, (matter && GRAIN[matter]) ?? 0)
    }
    m.userData.drawn = true
    return m
  }

  /** The material of a 3D file: its own colour and picture, in the ways of the style. */
  imported(
    color: string,
    map: THREE.Texture | null,
    opacity: number
  ): PaintedMaterial {
    const { wire, grey } = this.style
    return this.material(color, {
      side: THREE.DoubleSide,
      ...(map && !wire && !(grey && grey > 0.5) ? { map } : {}),
      ...(opacity < 1 ? { transparent: true, opacity, roughness: 0.1 } : {}),
    })
  }

  /** A box standing at a height, on the middle of its base. */
  box(
    to: THREE.Object3D,
    size: [w: number, h: number, d: number],
    at: [x: number, y: number, z: number],
    color: string,
    options?: MaterialOptions
  ): Painted {
    const [w, h, d] = size
    const edge = Math.min(this.fine ? 0.012 : 0.03, w / 4, h / 4, d / 4)
    const m: Painted = new THREE.Mesh(
      this.style.wire
        ? new THREE.BoxGeometry(w, h, d)
        : new RoundedBoxGeometry(w, h, d, 2, edge),
      this.material(color, options)
    )
    m.position.set(at[0], at[1] + h / 2, at[2])
    m.castShadow = m.receiveShadow = true
    to.add(m)
    return m
  }

  /** A soft box, for the furniture of the photo. */
  cushion(
    to: THREE.Object3D,
    size: [w: number, h: number, d: number],
    at: [x: number, y: number, z: number],
    color: string,
    radius = 0.06,
    tilt = 0,
    turn = 0
  ): Painted {
    const [w, h, d] = size
    const r = Math.min(radius, w / 2.05, h / 2.05, d / 2.05)
    const m: Painted = new THREE.Mesh(
      new RoundedBoxGeometry(w, h, d, 5, r),
      this.material(color)
    )
    m.position.set(at[0], at[1] + h / 2, at[2])
    m.rotation.set(tilt, turn, 0)
    m.castShadow = m.receiveShadow = true
    to.add(m)
    return m
  }

  /** A cylinder (a cone when its top is 0) standing at a height. */
  cylinder(
    to: THREE.Object3D,
    size: [top: number, bottom: number, h: number],
    at: [x: number, y: number, z: number],
    color: string,
    options?: MaterialOptions
  ): Painted {
    const m: Painted = new THREE.Mesh(
      new THREE.CylinderGeometry(size[0], size[1], size[2], 24),
      this.material(color, options)
    )
    m.position.set(at[0], at[1] + size[2] / 2, at[2])
    m.castShadow = true
    to.add(m)
    return m
  }

  private bushGeometry(r: number) {
    const { id, lush } = this.style
    if (id === "soft" || id === "wire") return new THREE.IcosahedronGeometry(r)
    const g = new THREE.IcosahedronGeometry(r, lush ? 9 : 5)
    if (!lush) return g
    const p = g.attributes.position
    const v = new THREE.Vector3()
    for (let i = 0; i < p.count; i++) {
      v.fromBufferAttribute(p, i)
      const n = v.clone().divideScalar(r)
      v.multiplyScalar(
        1 +
          0.1 *
            Math.sin(n.x * 7 + 1) *
            Math.sin(n.y * 6 + 2) *
            Math.sin(n.z * 8) +
          0.07 * Math.sin(n.x * 17 + n.y * 13) * Math.sin(n.z * 19 + n.y * 5)
      )
      p.setXYZ(i, v.x, v.y, v.z)
    }
    g.computeVertexNormals()
    return g
  }

  /** A ball of leaves. */
  ball(
    to: THREE.Object3D,
    r: number,
    at: [x: number, y: number, z: number],
    color: string
  ): Painted {
    const m: Painted = new THREE.Mesh(
      this.bushGeometry(r),
      this.material(color, { flatShading: true })
    )
    m.position.set(...at)
    m.castShadow = true
    to.add(m)
    return m
  }

  /** Leaves one by one, on a ball. */
  foliage(
    to: THREE.Object3D,
    r: number,
    at: [x: number, y: number, z: number],
    count: number,
    size: number,
    flat = 1
  ) {
    if (!this.leaf) {
      this.leaf = new THREE.PlaneGeometry(1, 0.55, 2, 1)
      const p = this.leaf.attributes.position
      for (let i = 0; i < p.count; i++) {
        const x = p.getX(i)
        p.setZ(i, -0.5 * x ** 2)
        if (Math.abs(x) > 0.4) p.setY(i, p.getY(i) * 0.15)
      }
      this.leaf.computeVertexNormals()
    }
    // A geometry of its own: a home taken down frees what it is made of.
    const m = new THREE.InstancedMesh(
      this.leaf.clone(),
      new THREE.MeshStandardMaterial({
        side: THREE.DoubleSide,
        roughness: 0.8,
      }),
      count
    )
    const one = new THREE.Object3D()
    const color = new THREE.Color()
    const base = new THREE.Color(this.color("#3b7d5c"))
    const rnd = random(
      r * 1000 + at[0] * 777 + at[1] * 333 + at[2] * 111 + 99991
    )
    for (let i = 0; i < count; i++) {
      const up = rnd() * 2 - 1
      const around = rnd() * Math.PI * 2
      const side = Math.sqrt(1 - up * up)
      const k = r * (0.62 + 0.42 * rnd())
      one.position.set(
        side * Math.cos(around) * k,
        up * k * flat,
        side * Math.sin(around) * k
      )
      const away = new THREE.Vector3(rnd() - 0.5, rnd() - 0.1, rnd() - 0.5)
      one.lookAt(
        one.position
          .clone()
          .multiplyScalar(2)
          .add(away.multiplyScalar(r * 1.6))
      )
      one.rotateZ(rnd() * Math.PI * 2)
      one.scale.setScalar(size * (0.7 + 0.7 * rnd()))
      one.updateMatrix()
      m.setMatrixAt(i, one.matrix)
      m.setColorAt(i, color.copy(base).multiplyScalar(0.65 + 0.75 * rnd()))
    }
    m.position.set(...at)
    m.castShadow = m.receiveShadow = true
    to.add(m)
  }

  /** A soft round spot: a shadow, a puff of air. */
  dot() {
    if (!this.spot) {
      const c = document.createElement("canvas")
      c.width = c.height = 32
      const x = c.getContext("2d")!
      const g = x.createRadialGradient(16, 16, 0, 16, 16, 16)
      g.addColorStop(0, "#fff")
      g.addColorStop(1, "#fff0")
      x.fillStyle = g
      x.fillRect(0, 0, 32, 32)
      this.spot = new THREE.CanvasTexture(c)
    }
    return this.spot
  }

  /** Floorboards, for the styles that do not draw the matters. */
  planks() {
    if (!this.wood) {
      const c = document.createElement("canvas")
      c.width = c.height = 256
      const x = c.getContext("2d")!
      const rnd = random(7)
      for (let i = 0; i < 8; i++)
        for (let j = 0; j < 2; j++) {
          x.fillStyle = `hsl(28 ${18 + rnd() * 8}% ${80 + rnd() * 14}%)`
          x.fillRect(j * 128 + (i % 2) * 64 - 64, i * 32, 127, 31)
          x.fillRect(j * 128 + (i % 2) * 64 + 64, i * 32, 127, 31)
        }
      this.wood = new THREE.CanvasTexture(c)
      this.wood.wrapS = this.wood.wrapT = THREE.RepeatWrapping
      this.wood.repeat.set(1 / 2.4, 1 / 1.4)
      this.wood.colorSpace = THREE.SRGBColorSpace
      this.wood.anisotropy = 4
    }
    return this.wood
  }
}

/** Takes an object off the scene and frees what it is made of. */
export function remove(o: THREE.Object3D | null | undefined) {
  if (!o) return
  o.removeFromParent()
  o.traverse((x) => {
    const m = x as Partial<THREE.Mesh>
    m.geometry?.dispose()
    if (Array.isArray(m.material)) for (const one of m.material) one.dispose()
    else if (!m.material?.userData.shared) m.material?.dispose()
  })
}
