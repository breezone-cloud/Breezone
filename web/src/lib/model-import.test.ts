import * as THREE from "three"
import { describe, expect, it } from "vitest"
import { area, boxOf, inside, type Point } from "./home-plan"
import {
  floorsByGroup,
  floorsByHeight,
  groundOf,
  groupsOf,
  guessRoles,
  guessScale,
  levelsOf,
  roomName,
  settle,
  spanOf,
  storeyOf,
  wallAngle,
} from "./model-import"

const box = (
  to: THREE.Object3D,
  [w, h, d]: [number, number, number],
  [x, y, z]: [number, number, number],
  name = ""
) => {
  const m = new THREE.Mesh(
    new THREE.BoxGeometry(w, h, d),
    new THREE.MeshStandardMaterial({ color: "#cccccc" })
  )
  m.position.set(x + w / 2, y + h / 2, z + d / 2)
  m.name = name
  to.add(m)
  return m
}

/** 8 × 6 m, cut by a wall at x = 5 that has a door of 2.1 m. */
function storey(to: THREE.Object3D, y: number) {
  const g = new THREE.Group()
  to.add(g)
  box(g, [8, 0.2, 6], [0, y - 0.2, 0])
  box(g, [8, 2.5, 0.2], [0, y, 0])
  box(g, [8, 2.5, 0.2], [0, y, 5.8])
  box(g, [0.2, 2.5, 6], [0, y, 0])
  box(g, [0.2, 2.5, 6], [7.8, y, 0])
  box(g, [0.1, 2.5, 4], [5, y, 0])
  box(g, [0.1, 0.4, 0.9], [5, y + 2.1, 4])
  box(g, [0.1, 2.5, 1.1], [5, y, 4.9])
  return g
}

function house() {
  const root = new THREE.Group()
  const all = new THREE.Group()
  root.add(all)
  storey(all, 0).name = "RDC"
  storey(all, 2.7).name = "Etage"
  const furniture = new THREE.Group()
  furniture.name = "Mobilier"
  all.add(furniture)
  box(furniture, [2, 0.8, 1], [1, 0, 1])
  box(furniture, [1.6, 0.5, 2], [1, 2.7, 1])
  const roof = new THREE.Group()
  roof.name = "Toiture"
  all.add(roof)
  box(roof, [9, 0.3, 7], [-0.5, 5.2, -0.5])
  const ceilings = new THREE.Group()
  ceilings.name = "Plafonds"
  all.add(ceilings)
  box(ceilings, [4.8, 0.02, 5.6], [0.2, 2.48, 0.2], "Salon_RDC")
  box(ceilings, [2.7, 0.02, 5.6], [5.1, 2.48, 0.2], "Cuisine_RDC")
  root.updateMatrixWorld(true)
  return root
}

const sizes = (polys: Point[][]) =>
  polys.map((p) => Math.round(area(p))).sort((a, b) => a - b)

describe("a 3D file", () => {
  it("tells its floors, its roof, its furniture and its rooms by its groups", () => {
    const groups = groupsOf(house())
    const roles = guessRoles(groups)
    expect(groups.map((g) => g.name)).toEqual([
      "RDC",
      "Etage",
      "Mobilier",
      "Toiture",
      "Plafonds",
    ])
    expect(roles).toEqual(["floor", "floor", "furniture", "roof", "rooms"])
    const floors = floorsByGroup(groups, roles)
    expect(floors.map((f) => [f.base, f.top])).toEqual([
      [0, 2.5],
      [2.7, 5.2],
    ])
    expect(groundOf(floors)).toBe(0)

    const [low, high] = levelsOf(groups, roles, floors, false)
    expect(low.rooms.map((r) => r.name)).toEqual(["Salon", "Cuisine"])
    expect(sizes(low.rooms.map((r) => r.poly))).toEqual([15, 27])
    // Nothing names the rooms of the other floor: its walls tell them, its door closed.
    expect(high.rooms.map((r) => r.name)).toEqual(["", ""])
    expect(sizes(high.rooms.map((r) => r.poly))).toEqual([15, 27])
    for (const r of high.rooms) expect(r.poly).toHaveLength(4)
    expect(high.rooms.some((r) => inside(r.poly, [2, 3]))).toBe(true)

    // Each has its own furniture, and stands on its own ground.
    expect(spanOf(low.parts.pieces.flatMap((p) => p.parts)).max.y).toBeCloseTo(
      0.8
    )
    expect(spanOf(high.parts.pieces.flatMap((p) => p.parts)).max.y).toBeCloseTo(
      0.5
    )
    expect([low.parts.roof.length, high.parts.roof.length]).toEqual([0, 1])
    expect(spanOf(high.parts.shell).min.y).toBeCloseTo(-0.2)
  })

  it("is cut by its heights when nothing is sorted", () => {
    const one = new THREE.Group()
    storey(one, 0)
    storey(one, 2.7)
    box(one, [9, 0.3, 7], [-0.5, 5.2, -0.5])
    one.updateMatrixWorld(true)
    const groups = groupsOf(one).map((g) => ({ ...g, name: "" }))
    const roles = groups.map(() => "floor" as const)
    const floors = floorsByHeight(groups, roles)
    expect(floors.map((f) => f.base)).toEqual([0, 2.7])
    const levels = levelsOf(groups, roles, floors, true)
    expect(spanOf(levels[0].parts.shell).max.y).toBeCloseTo(2.5)
    expect(spanOf(levels[1].parts.shell).max.y).toBeCloseTo(2.5)
    expect(levels[0].parts.roof).toHaveLength(0)
    expect(spanOf(levels[1].parts.roof).max.y).toBeCloseTo(2.8)
    expect(levels.map((l) => l.rooms.length)).toEqual([2, 2])
  })

  it("is put straight, in metres", () => {
    const root = house()
    root.scale.setScalar(100)
    root.rotation.y = (-20 * Math.PI) / 180
    root.updateMatrixWorld(true)
    const groups = groupsOf(root)
    const scale = guessScale(groups)
    const rot = wallAngle(groups)
    expect(scale).toBe(0.01)
    expect(rot).toBeCloseTo(20, 0)
    const put = settle(groups, { scale, rot: -rot, upright: false })
    const roles = guessRoles(put)
    const [low] = levelsOf(put, roles, floorsByGroup(put, roles), false)
    const b = boxOf(low.rooms.flatMap((r) => r.poly))!
    expect(
      [b.x0, b.y0, b.x1, b.y1].map((v) => Math.round(v * 10) / 10)
    ).toEqual([0.2, 0.2, 7.8, 5.8])
    // Every side goes along a wall.
    for (const { poly } of levelsOf(
      put,
      roles,
      floorsByGroup(put, roles),
      false
    )[1].rooms)
      poly.forEach((p, i) => {
        const q = poly[(i + 1) % poly.length]
        expect(p[0] === q[0] || p[1] === q[1]).toBe(true)
      })
  })

  it("lying on its back is stood up", () => {
    const root = house()
    root.rotation.x = Math.PI / 2
    root.updateMatrixWorld(true)
    const put = settle(groupsOf(root), { scale: 1, rot: 0, upright: true })
    const { min, max } = spanOf(put.flatMap((g) => g.parts))
    expect(max.y - min.y).toBeCloseTo(5.7)
  })

  it("gives its rooms names to read", () => {
    expect(roomName("Salle_de_bain__étage")).toBe("Salle de bain")
    expect(roomName("Étage")).toBe("Étage")
  })

  it("puts together the groups of a floor, whatever they hold", () => {
    const root = new THREE.Group()
    const group = (name: string) => {
      const g = new THREE.Group()
      g.name = name
      root.add(g)
      return g
    }
    storey(group("Maison - RDC murs"), 0)
    // Shutters, whose lowest point is high.
    box(group("Maison - RDC volets"), [2, 0.4, 0.1], [1, 1.75, 6])
    const grounds = group("Maison - RDC sols")
    box(grounds, [8, 0.3, 14], [0, -0.31, 0], "Dalle")
    box(grounds, [4.8, 0.01, 5.6], [0.2, 0, 0.2], "Salon")
    storey(group("Maison - Etage murs"), 2.7)
    // Nothing names the rooms under it: a ceiling all the same.
    box(group("Maison - Etage plafond"), [8, 0.02, 6], [0, 5.2, 0])
    const roofs = group("Maison - Toitures")
    box(roofs, [3, 0.3, 6], [8, 2.6, 0], "Toit bas")
    box(roofs, [9, 0.3, 7], [-0.5, 5.3, -0.5], "Toit haut")
    // A pipe goes down to the ground.
    box(roofs, [0.1, 2.6, 0.1], [11, 0, 0], "Descente")
    const next = group("Maison - Logement mitoyen")
    box(next, [8, 4.5, 6], [0, 0, 6.2])
    box(group("Maison - Vegetation"), [1, 2, 1], [12, 0, 12], "Olivier")
    box(group("Maison - Jardin"), [0.3, 0.2, 0.3], [14, 0, 12])
    root.updateMatrixWorld(true)

    const groups = groupsOf(root)
    const roles = guessRoles(groups)
    expect(roles).toEqual([
      "floor",
      "floor",
      "floor",
      "floor",
      "rooms",
      "roof",
      "land",
      "land",
      "land",
    ])
    const floors = floorsByGroup(groups, roles)
    expect(floors.map((f) => [f.base, f.groups])).toEqual([
      [0, [0, 1, 2]],
      [2.7, [3]],
    ])
    const [low, high] = levelsOf(groups, roles, floors, false)
    expect(spanOf(low.parts.roof).max.y).toBeCloseTo(2.9)
    expect(spanOf(high.parts.roof).min.y).toBeCloseTo(2.6)
    // Neither the ceiling nor the house next door is furniture, nor what has no name outside.
    expect(high.parts.pieces).toHaveLength(0)
    expect(low.parts.pieces.map((p) => [p.name, p.land])).toEqual([
      ["Olivier", true],
    ])
    expect(spanOf(low.parts.land).max.y).toBeCloseTo(4.5)
    // The walls make the rooms, the grounds name them; the slab names none.
    expect(low.rooms.map((r) => r.name)).toEqual(["Salon", ""])
  })

  it("tells an annexe with rooms from what stands in the garden", () => {
    const root = new THREE.Group()
    for (const name of ["RDC - annexe", "Toiture annexe", "Annexe carport"]) {
      const g = new THREE.Group()
      g.name = name
      box(g, [4, 2.5, 4], [0, 0, 0])
      root.add(g)
    }
    expect(guessRoles(groupsOf(root))).toEqual(["floor", "roof", "land"])
  })

  it("reads the floor in a name", () => {
    const names =
      "MAISON_-_RDC_murs|Etage_murs|Etage 2|2nd floor|R+1|Sous-sol|1er étage|Niveau 0|Murs"
    expect(names.split("|").map(storeyOf)).toEqual([
      "0",
      "etage",
      "2",
      "2",
      "1",
      "sous sol ",
      "1",
      "0",
      null,
    ])
  })
})
