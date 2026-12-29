import * as THREE from "three"
import { describe, expect, it } from "vitest"
import { oneSided } from "./model-faces"
import { groupsOf, merge, type Part } from "./model-import"

const box = (x: number, w = 5): Part => {
  const g = new THREE.BoxGeometry(w, 2.5, 0.2).translate(x, 1.25, 0)
  const flat = g.toNonIndexed().attributes
  return {
    color: "#ffffff",
    opacity: 1,
    map: null,
    position: flat.position.array as Float32Array,
    normal: flat.normal.array as Float32Array,
    uv: null,
  }
}

/** The same faces seen from the other side. */
const over = (p: Part): Part => {
  const back = (list: Float32Array, k: number) => {
    const out = new Float32Array(list.length)
    for (let i = 0; i < list.length; i += 9)
      for (let c = 0; c < 3; c++)
        for (let j = 0; j < 3; j++)
          out[i + 3 * c + j] = list[i + 3 * (2 - c) + j] * k
    return out
  }
  return { ...p, position: back(p.position, 1), normal: back(p.normal, -1) }
}

const volume = ({ position: p }: Part) => {
  let v = 0
  for (let i = 0; i < p.length; i += 9) {
    const [a, b, c] = [0, 3, 6].map((k) =>
      new THREE.Vector3().fromArray(p, i + k)
    )
    v += a.dot(b.cross(c)) / 6
  }
  return v
}

describe("the faces of a file", () => {
  it.each([
    ["the front first", (p: Part) => [p, over(p)]],
    ["the back first", (p: Part) => [over(p), p]],
  ])("written for both sides are kept once, %s", (_, both) => {
    const { parts, closed } = oneSided(merge(both(box(0))))
    expect(closed).toBe(true)
    expect(parts).toHaveLength(1)
    expect(parts[0].position).toHaveLength(12 * 9)
    expect(volume(parts[0])).toBeCloseTo(2.5)
  })

  it("keep the colour of the side seen from outside", () => {
    const [paint, back] = ["#ff0000", "#0000ff"]
    const { parts } = oneSided([
      { ...over(box(0)), color: back },
      { ...box(0), color: paint },
    ])
    expect(parts.map((p) => p.color)).toEqual([paint])
  })

  it("make solids, turned outwards, apart from the bare surfaces", () => {
    const sheet = box(20)
    const one = {
      ...sheet,
      position: sheet.position.slice(0, 18),
      normal: sheet.normal.slice(0, 18),
    }
    // Two walls, the second inside out, as one mesh.
    const made = oneSided(merge([box(0), over(box(9)), one])).parts
    expect(made.map((p) => [p.solid, p.position.length / 9])).toEqual([
      [true, 24],
      [false, 2],
    ])
    expect(volume(made[0])).toBeCloseTo(5)
  })

  it("are read once for a wall of several materials", () => {
    const root = new THREE.Group()
    for (const name of ["RDC", "Etage"]) {
      const wall = new THREE.Group()
      wall.name = name
      const p = box(0)
      const half = (a: number, b: number, color: string) => ({
        ...p,
        color,
        position: p.position.slice(a, b),
        normal: p.normal.slice(a, b),
      })
      for (const part of [half(0, 54, "#aa0000"), half(54, 108, "#00aa00")])
        for (const side of [part, over(part)]) {
          const g = new THREE.BufferGeometry()
          g.setAttribute(
            "position",
            new THREE.BufferAttribute(side.position, 3)
          )
          g.setAttribute("normal", new THREE.BufferAttribute(side.normal, 3))
          wall.add(
            new THREE.Mesh(
              g,
              new THREE.MeshStandardMaterial({ color: part.color })
            )
          )
        }
      root.add(wall)
    }
    root.updateMatrixWorld(true)
    const [low] = groupsOf(root)
    expect(low.parts.map((p) => p.solid)).toEqual([true, true])
    expect(low.parts.reduce((v, p) => v + volume(p), 0)).toBeCloseTo(2.5)
  })
})
