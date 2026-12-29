import * as THREE from "three"
import { describe, expect, it } from "vitest"
import type { Point } from "@/lib/home-plan"
import { roofCovered } from "./level-models"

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
})
