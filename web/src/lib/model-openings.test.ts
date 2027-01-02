import * as THREE from "three"
import { describe, expect, it } from "vitest"
import { openingHolds, type PlanLevel, type PlanRoom } from "./home-plan"
import type { Part } from "./model-import"
import {
  missingWindows,
  movedWindows,
  unknownWindows,
  windowAt,
  windowsOf,
  withWindows,
} from "./model-openings"
import { builtAfter, reshaped } from "./model-walls"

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
      // In the middle of a room, then along a partition: showers.
      box([0.02, 2, 1], [6, 0, 1], 0.4),
      box([0.02, 2, 1], [4.5, 0, 1], 0.4),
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

  it("are also the glass between two rooms, as a balcony may be one", () => {
    const shell = [
      ...walls,
      box([0.65, 1.1, 0.02], [1.05, 0.95, 0.05], 0.4),
      box([0.02, 2.1, 1.8], [4, 0.05, 1], 0.4),
      // The glass of a door.
      box([0.02, 1, 0.7], [4, 0.95, 3], 0.4),
    ]
    const found = windowsOf(shell, rooms)
    expect(found).toHaveLength(2)
    expect(found[1]).toMatchObject({ axis: "y", full: true, from: 0.95 })
    expect(found[1].at + found[1].off!).toBeCloseTo(4.01)
    expect(openingHolds(rooms, found[1])).toBe(true)
    // Found again, only what is not on the plan yet is added.
    expect(missingWindows(found, [found[0]])).toEqual([found[1]])
    expect(missingWindows(found, found)).toEqual([])
    // The same one drawn on the other side of its wall.
    const other = { ...found[1], at: 4.1, off: undefined }
    expect(missingWindows([found[1]], [other])).toEqual([])
  })

  it("are picked on the plan, in place of one drawn over them", () => {
    const shell = [...walls, box([0.02, 2.1, 1.8], [4, 0.05, 1], 0.4)]
    const glass = windowsOf(shell, rooms).filter((o) => o.axis === "y")
    const level = {
      id: "l",
      name: "l",
      h: 2.5,
      model: "m",
      rooms,
      openings: [],
      items: [],
    } as unknown as PlanLevel
    const openings = [
      {
        id: "o",
        kind: "window" as const,
        axis: "y" as const,
        at: 3.9,
        from: 1.2,
        w: 1.2,
      },
    ]
    const drawn = {
      ...level,
      openings,
      built: builtAfter(level, { rooms, openings }),
    }
    // The wall was built again around the one drawn.
    expect(reshaped(shell, drawn)).not.toBeNull()
    expect(unknownWindows(glass, drawn.openings)).toEqual(glass)
    expect(windowAt(glass, [4.1, 2])).toBe(glass[0])
    expect(windowAt(glass, [4.1, 3.5])).toBeUndefined()
    const known = withWindows(drawn, glass)
    expect(known.openings).toEqual(glass)
    expect(unknownWindows(glass, known.openings)).toEqual([])
    // As its file draws it.
    expect(reshaped(shell, known)).toBeNull()
  })

  it("leave the outer holes to be found when only a partition has glass", () => {
    const glass = box([0.02, 2.1, 1.8], [4, 0.05, 1], 0.4)
    expect(windowsOf([...walls, glass], rooms).map((o) => o.axis)).toEqual([
      "x",
      "y",
    ])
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
