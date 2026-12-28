import * as THREE from "three"
import { describe, expect, it } from "vitest"
import { openingHolds, type PlanRoom } from "./home-plan"
import type { Part } from "./model-import"
import { movedWindows, windowsOf } from "./model-openings"

const box = (
  [w, h, d]: [number, number, number],
  [x, y, z]: [number, number, number],
  opacity = 1
): Part => {
  const g = new THREE.BoxGeometry(w, h, d).toNonIndexed()
  g.translate(x + w / 2, y + h / 2, z + d / 2)
  return {
    color: "#cccccc",
    opacity,
    map: null,
    position: g.getAttribute("position").array as Float32Array,
    normal: g.getAttribute("normal").array as Float32Array,
    uv: null,
  }
}

const room = (id: string, x0: number, x1: number): PlanRoom => ({
  id,
  name: id,
  cover: "roof",
  poly: [
    [x0, 0.2],
    [x1, 0.2],
    [x1, 3.8],
    [x0, 3.8],
  ],
})
const rooms = [room("a", 0.2, 3.9), room("b", 4.1, 7.8)]

/** 8 × 4 m in two rooms, a hole of 1.5 × 1.2 m in the wall at the back and a door in front. */
const walls = [
  box([1, 2.5, 0.2], [0, 0, 0]),
  box([1.5, 0.9, 0.2], [1, 0, 0]),
  box([1.5, 0.4, 0.2], [1, 2.1, 0]),
  box([5.5, 2.5, 0.2], [2.5, 0, 0]),
  box([5, 2.5, 0.2], [0, 0, 3.8]),
  box([0.9, 0.4, 0.2], [5, 2.1, 3.8]),
  box([2.1, 2.5, 0.2], [5.9, 0, 3.8]),
  box([0.2, 2.5, 4], [0, 0, 0]),
  box([0.2, 2.5, 4], [7.8, 0, 0]),
]

describe("the windows of an imported floor", () => {
  it("are its outer glass, the two leaves of one together", () => {
    const shell = [
      ...walls,
      box([0.65, 1.1, 0.02], [1.05, 0.95, 0.05], 0.4),
      box([0.65, 1.1, 0.02], [1.8, 0.95, 0.05], 0.4),
      // Between two rooms, then in the middle of one: a partition, a shower.
      box([0.02, 2, 1.5], [4, 0, 1], 0.4),
      box([0.02, 2, 1], [6, 0, 1], 0.4),
      // On the terrace.
      box([3, 1, 0.02], [1, 0, 5], 0.4),
    ]
    const found = windowsOf(shell, rooms)
    expect(found).toHaveLength(1)
    expect(found[0]).toMatchObject({
      kind: "window",
      axis: "x",
      at: 0.2,
      from: 1,
      w: 1.5,
      sill: 0.95,
      top: 2.05,
      off: -0.14,
    })
    expect(found[0].full).toBeUndefined()
  })

  it("go down to the floor", () => {
    const glass = box([0.02, 2.1, 1.8], [7.9, 0.05, 1], 0.4)
    const [o] = windowsOf([...walls, glass], rooms)
    expect(o).toMatchObject({ axis: "y", at: 7.8, full: true, off: 0.11 })
  })

  it("are the holes of the walls in a file without glass, but the doors", () => {
    const found = windowsOf(walls, rooms)
    expect(found).toHaveLength(1)
    const [o] = found
    expect(o.at).toBe(0.2)
    expect(o.from).toBeCloseTo(1, 0)
    expect(o.w).toBeCloseTo(1.5, 0)
    expect(o.sill).toBeCloseTo(0.9, 1)
    expect(o.top).toBeCloseTo(2.1, 1)
  })

  it("follow the floor on the plan, and go with their room", () => {
    const found = windowsOf(walls, rooms)
    const at = rooms.map((r) => ({
      ...r,
      poly: r.poly.map(([x, y]): [number, number] => [x + 3, y - 1]),
    }))
    const moved = movedWindows(found, 3, -1, at)
    expect(moved).toHaveLength(1)
    expect(openingHolds(at, moved[0])).toBe(true)
    expect(movedWindows(found, 3, -1, [at[1]])).toHaveLength(0)
  })
})
