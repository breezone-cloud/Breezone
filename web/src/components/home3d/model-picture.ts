import { useEffect, useState } from "react"
import * as THREE from "three"
import type { Box, HomePlan, PlanLevel } from "@/lib/home-plan"
import { modelFor, useModels } from "./level-models"

export type ModelPicture = { url: string; box: Box }

/** An imported floor seen from above, its walls cut: what its rooms are drawn over. */
function draw(level: PlanLevel): ModelPicture | null {
  const pieces = modelFor(level)?.filter(
    (p) => p.layer !== "roof" && p.layer !== "piece" && !p.plug
  )
  if (!pieces?.length) return null
  const scene = new THREE.Scene()
  scene.background = new THREE.Color("#ffffff")
  const span = new THREE.Box3()
  const materials: THREE.Material[] = []
  for (const p of pieces) {
    const m = new THREE.MeshBasicMaterial({
      color: p.color,
      map: p.map,
      side: THREE.DoubleSide,
      transparent: p.opacity < 1,
      opacity: p.opacity,
    })
    materials.push(m)
    scene.add(new THREE.Mesh(p.geometry, m))
    p.geometry.computeBoundingBox()
    span.union(p.geometry.boundingBox!)
  }
  const [w, d] = [span.max.x - span.min.x, span.max.z - span.min.z]
  const k = 1200 / Math.max(w, d)
  const r = new THREE.WebGLRenderer({
    antialias: true,
    preserveDrawingBuffer: true,
  })
  try {
    r.setSize(Math.max(1, w * k), Math.max(1, d * k), false)
    const eye = new THREE.OrthographicCamera(
      span.min.x,
      span.max.x,
      -span.min.z,
      -span.max.z,
      0,
      100
    )
    // Everything over this height stays behind the eye.
    eye.position.y = 1.2
    eye.up.set(0, 0, -1)
    eye.lookAt(0, 0, 0)
    r.render(scene, eye)
    const url = r.domElement.toDataURL("image/webp", 0.85)
    const { min, max } = span
    return { url, box: { x0: min.x, y0: min.z, x1: max.x, y1: max.z } }
  } finally {
    for (const m of materials) m.dispose()
    r.dispose()
    r.forceContextLoss()
  }
}

export function useModelPicture(plan: HomePlan, level: PlanLevel | null) {
  const id = level?.model
  const ready = useModels(plan)
  const [made, setMade] = useState<{
    id: string
    picture: ModelPicture | null
  } | null>(null)
  useEffect(() => {
    if (!ready || !id || !level) return
    const wait = setTimeout(() => {
      let picture: ModelPicture | null = null
      try {
        picture = draw(level)
      } catch {
        // Without WebGL the rooms remain.
      }
      setMade({ id, picture })
    })
    return () => clearTimeout(wait)
  }, [ready, id, level])
  return made && made.id === id ? made.picture : null
}
