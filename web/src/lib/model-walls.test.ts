import { describe, expect, it } from "vitest"
import {
  area,
  facesRange,
  joinFaces,
  moveFaces,
  normalize,
  rectangle,
  wallFaces,
  wallRuns,
  wallsOf,
  withoutFaces,
  type PlanLevel,
  type PlanOpening,
  type PlanRoom,
  type Point,
} from "./home-plan"
import { eachTriangle, type Part } from "./model-import"
import {
  blocks,
  builtAfter,
  carved,
  erasedWith,
  reshaped,
  resized,
} from "./model-walls"

const room = (id: string, x0: number, x1: number): PlanRoom => ({
  id,
  name: id,
  cover: "roof",
  poly: rectangle(x0, 0.2, x1, 3.8),
})
/** Two rooms on both sides of a wall of 20 cm. */
const rooms = [room("a", 0.2, 3.9), room("b", 4.1, 7.8)]

const wall = (x0: number, x1: number, y0: number, y1: number) => ({
  x0,
  x1,
  y0,
  y1,
  z0: 0,
  z1: 2.5,
})
const shell = [
  blocks(
    [
      wall(0, 8, 0, 0.2),
      wall(0, 8, 3.8, 4),
      wall(0, 0.2, 0.2, 3.8),
      wall(7.8, 8, 0.2, 3.8),
      wall(3.9, 4.1, 0.2, 3.8),
    ],
    "#cccccc"
  ),
  blocks([{ x0: 0, x1: 8, y0: 0, y1: 4, z0: -0.2, z1: 0 }], "#885533"),
]

const level = (c: Partial<PlanLevel> = {}): PlanLevel => ({
  id: "l",
  name: "l",
  h: 2.5,
  slab: 0.2,
  rooms,
  openings: [],
  items: [],
  model: "m",
  ...c,
})
const changed = (c: Partial<PlanLevel>) => {
  const l = level()
  return { ...l, ...c, built: builtAfter(l, { ...l, ...c }) }
}
const middleWall = (list = rooms) => {
  const all = normalize(list)
  const walls = wallsOf(all)
  const w = walls.find((x) => x.ax === 1 && x.c === 3.9)!
  return { all, walls, w, faces: wallFaces(all, walls, w) }
}

/** What a line along x at this height goes through, from face to face. */
function crossed(parts: Part[], y: number, z: number) {
  const at: number[] = []
  eachTriangle(parts, ({ a, b, c, normal }) => {
    if (Math.abs(normal.x) < 0.98) return
    const side = (p: typeof a, q: typeof a) =>
      (q.z - p.z) * (z - p.y) - (q.y - p.y) * (y - p.z)
    const s = [side(a, b), side(b, c), side(c, a)]
    if (s.every((v) => v > 0) || s.every((v) => v < 0))
      at.push(Math.round(a.x * 100) / 100)
  })
  return [...new Set(at)].sort((p, q) => p - q)
}
const all = (l: PlanLevel) => {
  const r = reshaped(shell, l)!
  return [...r.shell, ...r.walls]
}

describe("a wall of an imported floor", () => {
  it("moves with its two faces", () => {
    const { all, faces } = middleWall()
    expect(faces.map((f) => f.c).sort()).toEqual([3.9, 4.1])
    expect(facesRange(faces).every((v) => Math.abs(v) >= 2.9)).toBe(true)
    // Less than its thickness, then more.
    for (const by of [0.1, 0.2, 1, -0.2]) {
      const to = moveFaces({ rooms: all, openings: [], cuts: [] }, faces, by)
      const xs = to.rooms.map((r) => r.poly.map((p) => p[0]))
      expect(Math.max(...xs[0])).toBeCloseTo(3.9 + by)
      expect(Math.min(...xs[1])).toBeCloseTo(4.1 + by)
    }
  })

  it("is moved in the model too, the others kept", () => {
    const { all: list, faces } = middleWall()
    const to = moveFaces({ rooms: list, openings: [], cuts: [] }, faces, 1)
    const l = changed({ rooms: to.rooms })
    expect(crossed(shell, 2, 1.2)).toEqual([0, 0.2, 3.9, 4.1, 7.8, 8])
    expect(crossed(all(l), 2, 1.2)).toEqual([0, 0.2, 4.9, 5.1, 7.8, 8])
    // Back where it was, the file is shown as it is.
    expect(reshaped(shell, { ...l, rooms })).toBeNull()
  })

  it("is one line between its rooms once its faces are joined", () => {
    const { all: list, faces } = middleWall()
    const door = (id: string, at: number) =>
      ({ id, kind: "door", axis: "y", at, from: 1.5, w: 0.9 }) as PlanOpening
    const openings = [door("d", 3.9), door("e", 4.1), door("f", 0.2)]
    const to = joinFaces({ rooms: list, openings, cuts: [] }, faces)!
    expect(to.c).toBe(4)
    expect(to.openings.map((o) => [o.id, o.at])).toEqual([
      ["d", 4],
      ["f", 0.2],
    ])
    const shared = wallsOf(to.rooms).find((x) => x.ax === 1 && x.c === 4)!
    expect(shared.rooms.map((r) => r.id).sort()).toEqual(["a", "b"])
    expect(joinFaces({ rooms: to.rooms, openings, cuts: [] }, [shared])).toBe(
      null
    )
    const l = changed({ rooms: to.rooms })
    expect(crossed(all(l), 2, 1.2)).toEqual([0, 0.2, 3.94, 4.06, 7.8, 8])
  })

  it("is joined between one room and the two across, slanted wall included", () => {
    const r = (id: string, poly: Point[]): PlanRoom => ({
      id,
      name: id,
      cover: "roof",
      poly,
    })
    const list = normalize([
      r("top", rectangle(0, 0, 8, 4)),
      r("left", [
        [0, 4.2],
        [4.4, 4.2],
        [4.3, 7],
        [0, 7],
      ]),
      r("right", [
        [4.5, 4.2],
        [8, 4.2],
        [8, 7],
        [4.5, 7],
      ]),
    ])
    const walls = wallsOf(list)
    const w = walls.find((x) => x.ax === 0 && x.c === 4)!
    const to = joinFaces(
      { rooms: list, openings: [], cuts: [] },
      wallFaces(list, walls, w)
    )!
    expect(to.c).toBe(4.1)
    const ys = to.rooms.map((x) => x.poly.map((p) => p[1]))
    expect(Math.max(...ys[0])).toBe(4.1)
    expect(Math.min(...ys[1])).toBe(4.1)
    expect(Math.min(...ys[2])).toBe(4.1)
  })

  it("goes with its two rooms made one", () => {
    const { all: list, walls, w } = middleWall()
    const one = withoutFaces(list, w, walls, 2)
    if (typeof one === "string") throw new Error(one)
    expect(area(one.poly)).toBeCloseTo(7.6 * 3.6)
    const l = changed({ rooms: [{ ...one.keep, poly: one.poly }] })
    expect(crossed(all(l), 2, 1.2)).toEqual([0, 0.2, 7.8, 8])
    // An outer one has nothing behind it.
    const outer = walls.find((x) => x.ax === 1 && x.c === 0.2)!
    expect(withoutFaces(list, outer, walls, 2)).toBe("outer")
  })

  it("is added, and an outer one moved with the ground", () => {
    const added = changed({
      rooms: [rooms[0], room("b", 4.1, 6), room("c", 6, 7.8)],
    })
    expect(crossed(all(added), 2, 1.2)).toEqual([
      0, 0.2, 3.9, 4.1, 5.94, 6.06, 7.8, 8,
    ])
    const wider = changed({ rooms: [rooms[0], room("b", 4.1, 9)] })
    expect(crossed(all(wider), 2, 1.2)).toEqual([0, 0.2, 3.9, 4.1, 9, 9.2])
    const narrower = changed({ rooms: [rooms[0], room("b", 4.1, 7)] })
    const left = all(narrower)
    expect(crossed(left, 2, 1.2)).toEqual([0, 0.2, 3.9, 4.1, 7, 7.2])
    for (const p of left)
      for (let i = 0; i < p.position.length; i += 3)
        expect(p.position[i]).toBeLessThan(7.21)
  })

  it("is opened by a door, closed where a window of the file goes", () => {
    const door: PlanOpening = {
      id: "d",
      kind: "door",
      axis: "y",
      at: 3.9,
      from: 1.5,
      w: 0.9,
    }
    const l = changed({ openings: [door] })
    expect(crossed(all(l), 2, 1.2)).toEqual([0, 0.2, 7.8, 8])
    expect(crossed(all(l), 2, 2.3)).toEqual([0, 0.2, 3.9, 4.1, 7.8, 8])
    expect(crossed(all(l), 3.2, 1.2)).toEqual([0, 0.2, 3.9, 4.1, 7.8, 8])
    expect(crossed(reshaped(shell, l)!.plugs, 2, 1.2)).toEqual([3.9, 4.1])

    // Half in its wall, at one end or the other.
    const slid = (o: PlanOpening) =>
      crossed(reshaped(shell, changed({ openings: [o] }))!.fittings, 1.7, 1.2)
    expect(slid({ ...door, slide: true })).toEqual([3.98, 4.02])
    expect(slid({ ...door, slide: true, hinge: true })).toEqual([])

    const window = { ...door, kind: "window", at: 0.2, off: -0.1 } as const
    const holed = [
      carved(shell[0], [
        { x0: -0.1, x1: 0.21, y0: 1.5, y1: 2.4, z0: 0.9, z1: 2.15 },
      ]),
    ]
    const before = level({ openings: [window] })
    const gone = { ...before, openings: [] }
    const r = reshaped(holed, { ...gone, built: builtAfter(before, gone) })!
    expect(crossed(holed, 2, 1.2)).toEqual([3.9, 4.1, 7.8, 8])
    expect(crossed([...r.shell, ...r.walls], 2, 1.2)).toEqual([
      0, 0.2, 3.9, 4.1, 7.8, 8,
    ])
  })

  it("is not built any more, inside or outside, up to the ceiling", () => {
    const gap = (at: number): PlanOpening => ({
      id: `g${at}`,
      kind: "gap",
      axis: "y",
      at,
      from: 0.2,
      w: 3.6,
    })
    const inner = changed({ openings: [gap(3.9)] })
    for (const z of [0.1, 1.2, 2.4])
      expect(crossed(all(inner), 2, z)).toEqual([0, 0.2, 7.8, 8])
    expect(reshaped(shell, inner)!.plugs).toEqual([])
    const outer = changed({ openings: [gap(7.8)] })
    expect(crossed(all(outer), 2, 1.2)).toEqual([0, 0.2, 3.9, 4.1])
  })

  it("that stops in its room goes, picked by its side or by its end", () => {
    const list = normalize([
      {
        id: "a",
        name: "a",
        cover: "roof",
        poly: [
          [0, 0],
          [3.9, 0],
          [3.9, 2],
          [4.1, 2],
          [4.1, 0],
          [8, 0],
          [8, 4],
          [0, 4],
        ],
      },
    ])
    const walls = wallsOf(list)
    for (const [ax, c, at] of [
      [1, 3.9, 1],
      [0, 2, 4],
    ]) {
      const w = walls.find((x) => x.ax === ax && x.c === c)!
      const one = withoutFaces(list, w, walls, at)
      if (typeof one === "string") throw new Error(one)
      expect(area(one.poly)).toBeCloseTo(32)
    }
  })

  it("that stops in its room stays there as one line, and still moves", () => {
    const own: PlanRoom = {
      ...rooms[0],
      poly: [
        [0.2, 0.2],
        [3.9, 0.2],
        [3.9, 2],
        [4.1, 2],
        [4.1, 0.2],
        [7.8, 0.2],
        [7.8, 3.8],
        [0.2, 3.8],
      ],
    }
    const before = level({ rooms: [own] })
    const list = normalize([own])
    const facesAt = (all: PlanRoom[], c: number) => {
      const walls = wallsOf(all)
      const w = walls.find((x) => x.ax === 1 && x.c === c)!
      return { walls, w, faces: wallFaces(all, walls, w) }
    }
    const from = { rooms: list, openings: [], cuts: [] }
    const to = joinFaces(from, facesAt(list, 3.9).faces)!
    expect(to.c).toBe(3.99)
    const next = { ...before, rooms: to.rooms }
    const l = { ...next, built: builtAfter(before, next) }
    expect(crossed(all(l), 1, 1.2)).toEqual([0, 0.2, 3.95, 4.05, 7.8, 8])

    const { walls, w, faces } = facesAt(to.rooms, 3.99)
    expect(faces).toHaveLength(2)
    expect(joinFaces(to, faces)).toBeNull()
    expect(facesRange(faces).every((v) => Math.abs(v) >= 2.9)).toBe(true)
    const moved = moveFaces(to, faces, 1).rooms
    expect(area(moved[0].poly)).toBeCloseTo(area(to.rooms[0].poly))
    expect(facesAt(moved, 4.99).faces).toHaveLength(2)
    // And it may go.
    const none = withoutFaces(to.rooms, w, walls, 1)
    if (typeof none === "string") throw new Error(none)
    expect(area(none.poly)).toBeCloseTo(7.6 * 3.6)
    // Drawn by its plan alone: an inner wall, not two outer ones.
    const inner = wallRuns(to.rooms, []).filter((r) => !r.out)
    expect(inner.map((r) => r.a[0])).toEqual([3.99, 4.01])
  })

  it("is rubbed out where the plan has no room, and comes back", () => {
    const l = changed({ rooms: [] })
    const without = {
      ...l,
      built: {
        ...l.built!,
        erased: [[3.8, 1, 4.2, 3] as const].map(
          (b) => [...b] as [number, number, number, number]
        ),
      },
    }
    expect(crossed(all(without), 2, 1.2)).toEqual([0, 0.2, 7.8, 8])
    // Beside it, and under it.
    expect(crossed(all(without), 3.5, 1.2)).toEqual([0, 0.2, 3.9, 4.1, 7.8, 8])
    expect(crossed(reshaped(shell, without)!.shell, 2, -0.1)).toEqual([0, 8])
    expect(reshaped(shell, l)).toBeNull()
  })

  it("stays when its room is only erased or traced", () => {
    const erased = changed({ rooms: [rooms[0]] })
    expect(reshaped(shell, erased)).toBeNull()
    const traced = changed({ rooms: [...rooms, room("c", 9, 12)] })
    expect(reshaped(shell, traced)).toBeNull()
    expect(builtAfter(level({ model: undefined }), level())).toBeUndefined()
  })
  it("goes with its room when the building is resized", () => {
    const one = level({ rooms: [room("a", 0.2, 7.8)] })
    const b = {
      id: "b",
      name: "b",
      x: 0,
      y: 0,
      rot: 0,
      roof: "flat" as const,
      ground: 0,
      levels: [one],
    }
    const [l] = resized(b, 9, 3.6).levels
    expect(l.built?.rooms).toEqual([one.rooms[0].poly])
    expect(reshaped(shell, l)).not.toBeNull()
  })
})

describe("erasedWith", () => {
  it("drops the parts the new one covers, and stops at the most a floor holds", () => {
    expect(erasedWith([[1, 1, 2, 2]], [0, 0, 3, 3])).toEqual([[0, 0, 3, 3]])
    const many = Array.from(
      { length: 200 },
      (_, i) => [i, 0, i + 1, 1] as [number, number, number, number]
    )
    expect(erasedWith(many, [0, 5, 1, 6])).toBeNull()
  })
})
