import * as THREE from "three"
import { describe, expect, it } from "vitest"
import type { Point } from "@/lib/home-plan"
import { blocks } from "@/lib/model-walls"
import { cutawayOf, modelOf, roofCovered, showModel } from "./level-models"

const square = (x: number, w: number, d: number): Point[] => [
  [x, 0],
  [x + w, 0],
  [x + w, d],
  [x, d],
]

const roof = (x: number, w: number, d: number) => ({
  layer: "roof" as const,
  geometry: new THREE.BoxGeometry(w, 0.2, d).translate(x + w / 2, 3, d / 2),
})

describe("the model of a floor", () => {
  it("loses the roof a floor added over it covers, not the one beside it", () => {
    expect(roofCovered([roof(-0.4, 8.8, 7.8)], [square(0, 8, 7)])).toBe(true)
    expect(roofCovered([roof(8, 2.4, 8)], [square(0, 8, 7)])).toBe(false)
    expect(roofCovered([], [square(0, 8, 7)])).toBe(false)
    expect(roofCovered([roof(0, 8, 7)], [])).toBe(false)
  })

  it("keeps its lamps apart from its low furniture, read once", () => {
    const box = (x0: number, z0: number, z1: number) =>
      blocks([{ x0, y0: 1, x1: x0 + 0.5, y1: 1.5, z0, z1 }], "#ffffff")
    showModel("lamps", {
      shell: [],
      furniture: [box(0, 0, 0.8), box(1, 2, 2.4), box(3, 0, 2)],
      roof: [],
      land: [],
      pieces: [],
    })
    const model = modelOf("lamps")!
    const level = { id: "l", name: "", h: 2.5, slab: 0.2, model: "lamps" }
    const plan = { ...level, rooms: [], openings: [], items: [] }
    const { fixed } = cutawayOf(plan, model, [])
    expect(fixed.tall.length).toBe(2)
    expect(fixed.blocks.map((b) => Math.round(b.max.y * 10))).toEqual([8])
    // Its walls drawn again make another list.
    expect(cutawayOf(plan, [...model], []).fixed).toBe(fixed)
  })
})
