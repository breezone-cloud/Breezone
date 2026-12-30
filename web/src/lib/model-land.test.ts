import { describe, expect, it } from "vitest"
import { spanOf, type Part } from "@/lib/model-import"
import { splitLand, splitSlab } from "@/lib/model-land"
import { blocks } from "@/lib/model-walls"

const block = (
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  z0: number,
  z1: number,
  color = "#ffffff"
): Part => blocks([{ x0, y0, x1, y1, z0, z1 }], color)

// A home of 8 × 6 m whose slab goes on under the house behind it, on a land with a hole there.
const own = { x0: 0, y0: 0, x1: 8, y1: 6 }
const grass = "#00ff00"
const land = [
  block(-10, -10, 20, 6, -0.4, -0.15, grass),
  block(-10, 6, 0, 20, -0.4, -0.15, grass),
  // A low wall and a hedge.
  block(-10, -10, 20, -9.8, -0.15, 0.4),
  block(-10, -9, -9, 20, -0.15, 2),
]
const nextDoor = block(-0.3, 6.3, 8.3, 14, 2.5, 4)
const walls = block(-0.2, -0.2, 8.2, 0, -0.15, 2.5)
const slab = block(-0.2, -0.2, 8.2, 14, -0.3, -0.01)

describe("the land of an imported home", () => {
  it("keeps its ground and what lies on it, apart from what stands higher", () => {
    const { low, tall } = splitLand([...land, nextDoor])
    expect(spanOf(low).max.y).toBeCloseTo(0.4)
    expect(spanOf(low).max.x).toBe(20)
    expect(spanOf(tall).max.y).toBe(4)
    expect(tall.length).toBe(2)
  })

  it("does not keep the slab of the house next door, and closes the ground there", () => {
    const cut = splitSlab([walls, slab], own, splitLand([...land, nextDoor]))!
    const { min, max } = spanOf(cut.shell)
    expect(max.z).toBeCloseTo(6.2)
    expect(max.y).toBe(2.5)
    expect(min.y).toBeCloseTo(-0.3)
    // It is closed where it was cut.
    const end = cut.shell.some((p) =>
      p.normal.some((n, i) => i % 3 === 2 && n > 0.9 && p.position[i] > 6)
    )
    expect(end).toBe(true)
    expect(spanOf(cut.off).max.z).toBeCloseTo(14)
    const [patch] = cut.patch
    expect(patch.color).toBe(grass)
    const ground = spanOf(cut.patch)
    expect(ground.max.y).toBeCloseTo(-0.155)
    expect(ground.min.z).toBeLessThan(6.2)
    expect(ground.max.z).toBeGreaterThan(14)
  })

  it("leaves a terrace, which nothing covers", () => {
    expect(splitSlab([walls, slab], own, splitLand(land))).toBeNull()
    expect(splitSlab([walls, slab], own, { low: land, tall: [] })).toBeNull()
  })
})
