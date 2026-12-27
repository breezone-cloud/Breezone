import { useEffect, useState } from "react"
import * as THREE from "three"
import { buildFurniture, FURNITURE } from "./furniture"
import { loadKit } from "./kit"
import { Paint, remove } from "./paint"
import { styleOf } from "./styles"

let pictures: ReadonlyMap<string, string> | null = null

/** A picture of each model of the catalogue, drawn once. */
function drawAll(): ReadonlyMap<string, string> {
  const made = new Map<string, string>()
  const style = styleOf("real")
  const r = new THREE.WebGLRenderer({
    antialias: true,
    alpha: true,
    preserveDrawingBuffer: true,
  })
  r.setSize(220, 165, false)
  r.toneMapping = THREE.ACESFilmicToneMapping
  const scene = new THREE.Scene()
  const sun = new THREE.DirectionalLight("#fff1dc", 2.6)
  sun.position.set(-3, 6, 5)
  scene.add(new THREE.HemisphereLight("#ffffff", "#b9a98f", 2.2), sun)
  const camera = new THREE.PerspectiveCamera(28, 220 / 165, 0.1, 100)
  const paint = new Paint(style)
  for (const kind of FURNITURE.keys()) {
    const o = buildFurniture(paint, kind)
    scene.add(o)
    const s = new THREE.Box3()
      .setFromObject(o)
      .getBoundingSphere(new THREE.Sphere())
    const far = (s.radius / Math.sin((14 * Math.PI) / 180)) * 0.95
    camera.position
      .set(0.55, 0.5, 0.8)
      .normalize()
      .multiplyScalar(far)
      .add(s.center)
    camera.lookAt(s.center)
    r.render(scene, camera)
    made.set(kind, r.domElement.toDataURL("image/webp", 0.9))
    remove(o)
  }
  paint.dispose()
  r.dispose()
  r.forceContextLoss()
  return made
}

export function useFurniturePictures() {
  const [drawn, setDrawn] = useState(pictures)
  useEffect(() => {
    if (pictures) return
    let gone = false
    void loadKit().then(() => {
      if (gone) return
      try {
        pictures ??= drawAll()
        setDrawn(pictures)
      } catch {
        // Without WebGL the names remain.
      }
    })
    return () => {
      gone = true
    }
  }, [])
  return drawn
}
