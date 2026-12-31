import { describe, expect, it } from "vitest"
import {
  area,
  normalize,
  rectangle,
  wallsOf,
  type PlanRoom,
  type Point,
} from "./home-plan"
import {
  endOf,
  named,
  parted,
  pathTo,
  reachOf,
  traced,
  type Path,
} from "./wall-path"

const room = (id: string, poly: Point[]): PlanRoom => ({
  id,
  name: id,
  cover: "roof",
  poly,
})
// A wall 20 cm thick comes from the right and stops 40 cm before the left one.
const open = () =>
  normalize([
    room("a", [
      [0, 0],
      [6, 0],
      [6, 2],
      [0.4, 2],
      [0.4, 2.2],
      [6, 2.2],
      [6, 4],
      [0, 4],
    ]),
  ])
const outlines = (path: Path | null) => {
  const made = path && traced(path)
  if (!Array.isArray(made)) throw new Error(`${made}`)
  return made
}
const areas = (polys: Point[][]) =>
  polys.map((p) => Math.round(area(p) * 100) / 100).sort((a, b) => a - b)

describe("a wall traced from one place to another", () => {
  it("closes what a wall left open, from side to side", () => {
    const path = pathTo(open(), [0.05, 2.15], [0.35, 2.12])!
    expect([path.from, path.to]).toEqual([true, true])
    // In the middle of the end of the wall.
    expect(path.points).toEqual([
      [0, 2.1],
      [0.4, 2.1],
    ])
    expect(areas(outlines(path))).toEqual([10.84, 12.04])
  })

  it("stops on the first wall it meets, and goes on with corners", () => {
    const rooms = [room("a", rectangle(0, 0, 6, 4))]
    const across = pathTo(rooms, [2, 0.1], [2.2, 9])!
    expect(across.points).toEqual([
      [2, 0],
      [2, 4],
    ])
    expect(areas(outlines(across))).toEqual([8, 16])
    const first = pathTo(rooms, [2, 0.1], [2, 1.5])!
    expect([first.to, first.points[1]]).toEqual([false, [2, 1.5]])
    const corner = pathTo(rooms, first, [0.1, 1.6])!
    expect(areas(outlines(corner))).toEqual([3, 21])
    // Back over itself.
    expect(pathTo(rooms, pathTo(rooms, first, [3, 1.5])!, [3, 0.1])).not.toBe(
      null
    )
  })

  it("may stop in the room, a corner included, but not float", () => {
    const rooms = [room("a", rectangle(0, 0, 6, 4))]
    const first = pathTo(rooms, [2, 0.1], [2, 1.5])!
    const [one] = outlines(first)
    expect(area(one)).toBeCloseTo(24 - 0.02 * 1.5)
    const [bent] = outlines(pathTo(rooms, first, [3, 1.5]))
    expect(area(bent)).toBeCloseTo(24 - 0.02 * 2.5, 2)
    expect(normalize([room("a", bent)])[0].poly).toHaveLength(10)
    // The same traced the other way.
    const back = pathTo(rooms, [2, 1.5], [2, 0])!
    expect([back.from, back.to]).toEqual([false, true])
    expect(area(outlines(back)[0])).toBeCloseTo(24 - 0.02 * 1.5)
    expect(traced(pathTo(rooms, [2, 1.5], [3, 1.5])!)).toBe("free")
  })

  it("starts from the face of the wall it goes away from", () => {
    const rooms = [
      room("a", rectangle(0, 0, 3.9, 4)),
      room("b", rectangle(4.1, 0, 8, 4)),
    ]
    expect(pathTo(rooms, [4, 2], [6, 2])!.points[0]).toEqual([4.1, 2])
    expect(pathTo(rooms, [4, 2], [2, 2])!.points[0]).toEqual([3.9, 2])
  })
})

describe("the end of a wall", () => {
  const ofOpen = () => wallsOf(open()).find((w) => w.ax === 1 && w.c === 0.4)!

  it("is told from the other walls", () => {
    expect(endOf(open(), ofOpen())).toBe(-1)
    expect(reachOf(ofOpen(), -1)).toBeCloseTo(0.4)
    const others = wallsOf(open()).filter((w) => endOf(open(), w) !== null)
    expect(others).toHaveLength(1)
  })

  it("makes two rooms once it reaches the wall across", () => {
    const [a] = open()
    const closed = a.poly.map(([x, y]): Point => [x === 0.4 ? 0 : x, y])
    const two = parted([{ ...a, room_id: 3, poly: closed }], "new")
    expect(two.map((r) => [r.name, r.room_id])).toEqual([
      ["a", 3],
      ["new", undefined],
    ])
    expect(areas(two.map((r) => r.poly))).toEqual([10.8, 12])
    expect(parted(open(), "new")).toEqual(open())
  })

  it("keeps the settings of the room on both sides", () => {
    const r = { ...room("a", []), floor: "tile" as const }
    const [, small] = named(
      r,
      [rectangle(0, 0, 1, 1), rectangle(1, 0, 4, 1)],
      "new"
    )
    expect([small.floor, small.cover]).toEqual(["tile", "roof"])
  })
})
