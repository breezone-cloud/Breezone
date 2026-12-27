import { describe, expect, it } from "vitest"
import { newBuilding, type HomePlan, type Point } from "./home-plan"
import {
  alignTwo,
  around,
  imageCorners,
  imageFrom,
  laidFrom,
  nextTo,
  onFloor,
  onImage,
  straightLine,
  stretch,
  withImage,
  type Laid,
} from "./plan-image"

const near = (a: Point, b: Point) => {
  expect(a[0]).toBeCloseTo(b[0], 3)
  expect(a[1]).toBeCloseTo(b[1], 3)
}
const LAID: Laid = { of: [100, 50], at: [4, 3], k: 0.01, rot: 90, flip: false }

describe("an image on a floor", () => {
  it("goes from pixels to metres and back, turned clockwise and mirrored", () => {
    near(onFloor(LAID, [200, 50]), [4, 4])
    near(onFloor({ ...LAID, flip: true }, [200, 50]), [4, 2])
    for (const rot of [0, 33, 180, 271])
      for (const flip of [false, true]) {
        const l = { ...LAID, rot, flip }
        near(onImage(l, onFloor(l, [17, 230])), [17, 230])
      }
  })

  it("turns and grows around a point that stays", () => {
    const p: Point = [180, 20]
    const next = around(LAID, p, { rot: 370, k: 0.02 })
    near(onFloor(next, p), onFloor(LAID, p))
    expect(next.rot).toBe(10)
  })

  it("puts two of its points over two of the floor", () => {
    for (const flip of [false, true]) {
      const l = { ...LAID, flip }
      const a: Point = [10, 10]
      const b: Point = [310, 410]
      // 500 px are 5 m long.
      const next = alignTwo(l, a, [1, 1], b, [1, 6])
      near(onFloor(next, a), [1, 1])
      near(onFloor(next, b), [1, 6])
      expect(stretch(l, a, [1, 1], b, [1, 6])).toBeCloseTo(1)
      expect(stretch(l, a, [1, 1], b, [1, 7])).toBeCloseTo(1.2)
    }
  })

  it("is kept where it was once cut", () => {
    const l = { ...LAID, rot: 30, flip: true }
    const cut = { x: 40, y: 60, w: 200, h: 100 }
    const kept = imageFrom("a", l, cut)
    expect([kept.w, kept.d]).toEqual([2, 1])
    const again = laidFrom(kept, 200, 100)
    near(onFloor(again, [0, 0]), onFloor(l, [40, 60]))
    near(onFloor(again, [200, 100]), onFloor(l, [240, 160]))
    near(imageCorners(kept)[2], onFloor(l, [240, 160]))
  })

  it("straightens the line of the scale only when it nearly is", () => {
    expect(straightLine([0, 0], [500, 4])).toEqual([500, 0])
    expect(straightLine([0, 0], [500, 40])).toEqual([500, 40])
  })
})

describe("the floor of an image", () => {
  const building = newBuilding(
    "Maison",
    { level: "RDC", room: "Pièce" },
    [10, 8]
  )
  const [ground] = building.levels
  const plan: HomePlan = {
    version: 1,
    site: { w: 20, d: 16, north: 0, items: [] },
    buildings: [building],
    devices: [],
  }
  const image = { id: "a", x: 1, y: 1, w: 2, d: 2, rot: 0 }

  it("keeps its rooms, but the one of a plan nobody drew", () => {
    const at = { level: ground.id }
    const kept = withImage(plan, at, image).plan.buildings[0].levels[0]
    expect([kept.rooms.length, kept.image]).toEqual([1, image])
    const blank = withImage(plan, at, image, true).plan.buildings[0].levels[0]
    expect([blank.rooms, blank.openings]).toEqual([[], []])
  })

  it("is added at its rank, the ground floor staying on the ground", () => {
    const add = (at: number) =>
      withImage(plan, { building: building.id, at, name: "Neuf" }, image)
    const under = add(0)
    const [b] = under.plan.buildings
    expect(b.levels.map((l) => l.name)).toEqual(["Neuf", "RDC"])
    expect([b.ground, b.levels[0].id]).toEqual([1, under.level])
    expect(add(1).plan.buildings[0].ground).toBe(0)
    expect(nextTo(b, { level: under.level })?.name).toBe("RDC")
    expect(nextTo(building, { building: "x", at: 1, name: "" })?.name).toBe(
      "RDC"
    )
    expect(nextTo(building, { level: ground.id })).toBeNull()
  })
})
