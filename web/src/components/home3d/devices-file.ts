import * as THREE from "three"
import { LOOKS } from "./looks"
import { buildDevice } from "./models"
import { Paint } from "./paint"
import { lumpsFile, lumpsOf, type Role } from "./scene-file"
import { styleOf } from "./styles"

/** Where the ceiling is while the models are made: what goes up to it is brought back to one metre. */
const UP = 10

/**
 * The models of the devices for the mobile app, one frame by look. `part` says what the app changes:
 * `glow`, `led`, `screen`, `fire`, `slats` (one metre by one metre) and `rise`, which goes from its own
 * height up to the ceiling.
 */
export function devicesFile() {
  const paint = new Paint(styleOf("real"))
  const scene = new THREE.Scene()
  const roles = new Map<THREE.Object3D, Role>()
  for (const { id } of LOOKS) {
    const m = buildDevice(paint, id, UP, { w: 1, bottom: 0, top: 1 })
    // The app moves the air by itself.
    m.wind?.removeFromParent()
    const say = (o: THREE.Object3D | undefined, part: Role["part"]) =>
      o && roles.set(o, { part })
    roles.set(m.o, { frame: id })
    for (const g of m.glow) say(g, "glow")
    for (const f of m.fire ?? []) say(f, "fire")
    say(m.led, "led")
    say(m.screen, "screen")
    say(m.slats?.mesh, "slats")
    for (const o of m.o.children as THREE.Mesh[]) {
      o.geometry.computeBoundingBox()
      const { min, max } = o.geometry.boundingBox!
      if (max.y - min.y < UP / 2) continue
      const from = Math.round((o.position.y + min.y) * 1000) / 1000
      o.scale.y = 1 / (max.y - min.y)
      o.position.y = 0.5
      roles.set(o, { part: "rise", from })
    }
    scene.add(m.o)
  }
  return lumpsFile(lumpsOf(scene, roles))
}
