import { describe, expect, it } from "vitest"
import { area, type Point } from "./home-plan"
import { closedAtPassages, gapsOf } from "./passages"

const sizes = (polys: Point[][]) =>
  polys.map((p) => Math.round(area(p) * 100) / 100).sort((a, b) => b - a)

/** 6 × 4 m, then 6 × 3 m behind a wall of 30 cm with a passage of `w` at `x`. */
const two = (x: number, w: number): Point[] => [
  [0, 0],
  [6, 0],
  [6, 4],
  [x + w, 4],
  [x + w, 4.3],
  [6, 4.3],
  [6, 7.3],
  [0, 7.3],
  [0, 4.3],
  [x, 4.3],
  [x, 4],
  [0, 4],
]

describe("the narrow passages of an imported floor", () => {
  it("are where a room ends, without a wall", () => {
    const { polys, passages } = closedAtPassages([two(2, 0.9)])
    // The thickness of the wall goes to the larger room.
    expect(sizes(polys)).toEqual([24.27, 18])
    expect(gapsOf(passages)).toMatchObject([
      { kind: "gap", axis: "x", at: 4.3, from: 2, w: 0.9, off: 0 },
    ])
  })

  it("are found from left to right and back to front, either way round", () => {
    const turned = two(2, 0.9).map(([x, y]): Point => [y, x])
    for (const poly of [turned, [...turned].reverse()]) {
      const { polys, passages } = closedAtPassages([poly])
      expect(sizes(polys)).toEqual([24.27, 18])
      expect(gapsOf(passages)).toMatchObject([
        { axis: "y", at: 4.3, from: 2, w: 0.9 },
      ])
    }
  })

  it("leave what is wide open as one room", () => {
    const open = two(2, 1.6)
    expect(closedAtPassages([open])).toEqual({ polys: [open], passages: [] })
  })

  it("close a corridor where it meets a room, not where it turns", () => {
    // 5 × 4 m, a corridor of 1 m that goes down, then right.
    const poly: Point[] = [
      [0, 0],
      [5, 0],
      [5, 4],
      [3, 4],
      [3, 7],
      [6, 7],
      [6, 8],
      [2, 8],
      [2, 4],
      [0, 4],
    ]
    const { polys } = closedAtPassages([poly])
    expect(sizes(polys)).toEqual([20, 7])
  })

  it("do not make a room of a recess", () => {
    const niche: Point[] = [
      [0, 0],
      [5, 0],
      [5, 4],
      [3, 4],
      [3, 4.6],
      [2, 4.6],
      [2, 4],
      [0, 4],
    ]
    expect(closedAtPassages([niche]).polys).toHaveLength(1)
  })
})
