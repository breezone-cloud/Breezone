import { describe, expect, it } from "vitest"
import {
  fillingsOf,
  freeSpot,
  gapsAlong,
  heldOpenings,
  moveFaces,
  setGaps,
  againstWall,
  altitudes,
  area,
  buildingCentre,
  cutPlace,
  cutRooms,
  cutWall,
  type Cut,
  facing,
  inside,
  middle,
  moveOpenings,
  moveWall,
  nearestInside,
  newBuilding,
  newLevel,
  normalize,
  openingHolds,
  openingSpot,
  railsOf,
  rectangle,
  slantedWalls,
  spills,
  stand,
  tidy,
  uncovered,
  unite,
  wallRange,
  wallRuns,
  wallsOf,
  withoutWall,
  type HomePlan,
  type PlanOpening,
  type PlanRoom,
  type Point,
} from "./home-plan"

const room = (id: string, poly: Point[]): PlanRoom => ({
  id,
  name: id,
  poly,
  cover: "roof",
})
// a | b over c, the wall of c along both.
const flat = () =>
  normalize([
    room("a", rectangle(0, 0, 6, 5)),
    room("b", rectangle(6, 0, 10, 5)),
    room("c", rectangle(0, 5, 10, 8)),
  ])
const wall = (rooms: PlanRoom[], ax: 0 | 1, c: number, cuts = []) =>
  wallsOf(rooms, cuts).find((w) => w.ax === ax && w.c === c)!
const areas = (rooms: PlanRoom[]) =>
  Object.fromEntries(rooms.map((r) => [r.id, area(r.poly)]))
const door = (o: Partial<PlanOpening> = {}): PlanOpening => ({
  id: "o",
  kind: "door",
  axis: "y",
  at: 6,
  from: 2,
  w: 0.9,
  ...o,
})

describe("the walls", () => {
  it("are shared by the rooms on both sides", () => {
    const rooms = flat()
    expect(wall(rooms, 1, 6).rooms.map((r) => r.id)).toEqual(["a", "b"])
    const across = wall(rooms, 0, 5)
    expect([across.a, across.b, across.rooms.length]).toEqual([0, 10, 3])
  })

  it("move for both rooms, and keep the whole surface", () => {
    const rooms = flat()
    const moved = moveWall(rooms, wall(rooms, 1, 6), 7)
    expect(areas(moved)).toEqual({ a: 35, b: 15, c: 30 })
  })

  it("stop 40 cm before the one across the room", () => {
    const rooms = normalize([
      room("a", rectangle(0, 0, 2, 5)),
      room("b", rectangle(2, 0, 10, 5)),
    ])
    expect(wallRange(wall(rooms, 1, 2))).toEqual([0.4, 5])
  })

  it("once cut, move part by part and make an L", () => {
    const rooms = cutWall(flat(), wall(flat(), 0, 5), 6)
    const part = wallsOf(rooms, [{ ax: 0, c: 5, at: 6 }]).find(
      (w) => w.ax === 0 && w.c === 5 && w.a === 6
    )!
    const moved = moveWall(rooms, part, 4)
    expect(areas(moved)).toEqual({ a: 30, b: 16, c: 34 })
  })

  it("are whole again without their cut, which may go anywhere else along them", () => {
    const across = (cuts: Cut[]) =>
      wallsOf(cutRooms(flat(), cuts), cuts)
        .filter((w) => w.ax === 0 && w.c === 5)
        .map((w) => [w.a, w.b])
    expect(across([{ ax: 0, c: 5, at: 3 }])).toEqual([
      [0, 3],
      [3, 10],
    ])
    expect(across([])).toEqual([[0, 10]])
    const whole = wall(flat(), 0, 5)
    expect(cutPlace(whole, 8.04)).toBe(8)
    // The corner of the wall between the two rooms is near.
    expect(cutPlace(whole, 6.2)).toBe(6)
    expect(cutPlace(whole, 0.1)).toBeNull()
    // As near to each end as a cut may go.
    expect(cutPlace({ ...whole, b: 8 }, 7.7)).toBe(7.7)
    expect(cutPlace(whole, 0.3)).toBe(0.3)
  })

  it("tell the slanted ones apart", () => {
    const poly: Point[] = [
      [0, 0],
      [4, 0],
      [2, 3],
      [0, 3],
    ]
    expect(slantedWalls([room("a", poly)])).toHaveLength(1)
  })
})

describe("the rooms", () => {
  it("are shared and united again", () => {
    const [l, r] = [rectangle(0, 0, 2, 4), rectangle(2, 0, 6, 4)]
    const [a, b] = normalize([room("a", l), room("b", r)])
    const one = normalize([room("a", unite(a.poly, b.poly)!)])[0]
    expect([area(one.poly), one.poly.length]).toEqual([24, 4])
  })

  it("become one when a part of a longer wall goes", () => {
    const rooms = flat()
    const across = wall(rooms, 0, 5)
    const left = withoutWall(rooms, across, 2)
    const right = withoutWall(rooms, across, 9)
    if (typeof left === "string" || typeof right === "string") throw left
    // The larger one stays: 30 m² for both on the left.
    expect([left.keep.id, left.gone.id, area(left.poly)]).toEqual([
      "a",
      "c",
      60,
    ])
    expect([right.keep.id, right.gone.id, area(right.poly)]).toEqual([
      "c",
      "b",
      50,
    ])
    expect(withoutWall(rooms, wall(rooms, 0, 0), 2)).toBe("outer")
    // A terrace is not a room to join.
    const terrace = rooms.map((r) => (r.id === "c" ? { ...r, out: true } : r))
    expect(withoutWall(terrace, wall(terrace, 0, 5), 2)).toBe("outer")
  })

  it("that do not touch do not unite", () => {
    expect(unite(rectangle(0, 0, 1, 1), rectangle(3, 3, 4, 4))).toBeNull()
  })

  it("have their name inside, an L too", () => {
    const l: Point[] = [
      [0, 0],
      [10, 0],
      [10, 1],
      [1, 1],
      [1, 10],
      [0, 10],
    ]
    expect(inside(l, middle(l))).toBe(true)
  })
})

describe("the openings", () => {
  it("go on the nearest wall, not over another", () => {
    const rooms = flat()
    expect(openingSpot(rooms, [], [6.1, 2.5], 0.9)).toEqual({
      axis: "y",
      at: 6,
      from: 2.05,
      w: 0.9,
    })
    expect(openingSpot(rooms, [door()], [6.1, 2.5], 0.9)).toBeNull()
    expect(openingSpot(rooms, [], [3, 2.5], 0.9)).toBeNull()
  })

  it("follow their wall, and hold only in one", () => {
    const rooms = flat()
    const w = wall(rooms, 1, 6)
    const [o] = moveOpenings([door()], w, 7)
    expect(o.at).toBe(7)
    expect(openingHolds(moveWall(rooms, w, 7), o)).toBe(true)
    expect(openingHolds(rooms, o)).toBe(false)
    expect(openingHolds(rooms, door({ from: 4.5 }))).toBe(false)
  })
})

describe("a thick wall", () => {
  it("is filled between its faces, but where a room or nothing is", () => {
    // 35 cm between a and b, and a passage between them.
    const rooms = normalize([
      room("a", rectangle(0, 0, 8, 4)),
      room("b", rectangle(0, 4.35, 3, 8)),
      room("c", rectangle(5, 4.35, 8, 8)),
    ])
    const of = (openings: PlanOpening[]) =>
      fillingsOf(rooms, wallsOf(rooms), openings).map((f) => [
        f.c0,
        f.c1,
        f.a,
        f.b,
      ])
    expect(of([])).toEqual([
      [4, 4.35, 0, 3],
      [4, 4.35, 5, 8],
    ])
    const gap = door({ kind: "gap", axis: "x", at: 4, from: 1, w: 1 })
    expect(of([gap])).toEqual([
      [4, 4.35, 0, 1],
      [4, 4.35, 2, 3],
      [4, 4.35, 5, 8],
    ])
    expect(fillingsOf(flat(), wallsOf(flat()), [])).toEqual([])
    // Another wall meets it: no hole there.
    const met = normalize([
      room("a", rectangle(0, 0, 8, 4)),
      room("b", rectangle(0, 4.35, 3, 8)),
      room("c", rectangle(3.1, 4.35, 8, 8)),
    ])
    expect(fillingsOf(met, wallsOf(met), [])).toEqual([
      { ax: 0, c0: 4, c1: 4.35, a: 0, b: 8 },
      { ax: 1, c0: 3, c1: 3.1, a: 4.35, b: 8 },
    ])
  })
})

describe("a wall that is not built", () => {
  const part = (ax: 0 | 1, c: number, a: number, b: number) => ({ ax, c, a, b })
  const spans = (l: PlanOpening[]) =>
    l.filter((o) => o.kind === "gap").map((o) => [o.at, o.from, o.w])

  it("takes its doors with it, and comes back in part", () => {
    const gone = setGaps([door()], [part(1, 6, 0, 5)], true)
    expect(gone.map((o) => o.kind)).toEqual(["gap"])
    const back = setGaps(gone, [part(1, 6, 1, 3)], false)
    expect(spans(back)).toEqual([
      [6, 0, 1],
      [6, 3, 2],
    ])
    expect(gapsAlong(back, part(1, 6, 0, 5)).map((p) => p.gap)).toEqual([
      true,
      false,
      true,
    ])
  })

  it("is left out of what is built, between rooms and outside", () => {
    const rooms = flat()
    const on = (openings: PlanOpening[]) =>
      wallRuns(rooms, openings).map((r) => [...r.a, ...r.b].join())
    expect(on([])).toContain("6,0,6,5")
    expect(on(setGaps([], [part(1, 6, 0, 5)], true))).not.toContain("6,0,6,5")
    const outer = on(setGaps([], [part(1, 0, 0, 3)], true))
    expect(outer).toContain("0,3,0,8")
    expect(outer).not.toContain("0,0,0,8")
  })

  it("follows its wall and those it ends on", () => {
    const rooms = flat()
    const openings = setGaps([], [part(1, 6, 0, 5)], true)
    const from = { rooms, openings, cuts: [] }
    expect(spans(moveFaces(from, [wall(rooms, 1, 6)], 1).openings)).toEqual([
      [7, 0, 5],
    ])
    const longer = moveFaces(from, [wall(rooms, 0, 5)], 1)
    expect(spans(longer.openings)).toEqual([[6, 0, 6]])
    // Only the part that still has a wall is kept.
    expect(
      spans(heldOpenings(rooms, setGaps([], [part(1, 6, 0, 9)], true)))
    ).toEqual([[6, 0, 5]])
  })
})

describe("a building", () => {
  const house = () => {
    const b = newBuilding("Maison", { level: "RDC", room: "Pièce" }, [15, 10])
    const up = { ...newLevel("Étage"), slab: 0.3 }
    const cellar = { ...newLevel("Cave"), h: 2.2 }
    return { ...b, ground: 1, levels: [cellar, ...b.levels, up] }
  }

  it("has its floors over and under the ground", () => {
    expect(altitudes(house())).toEqual([-2.4, 0, 2.8])
  })

  it("turns around its middle", () => {
    const b = house()
    const turned = stand(b, buildingCentre(b), 90)
    expect(buildingCentre(turned).map((v) => Math.round(v * 100))).toEqual([
      1500, 1000,
    ])
  })

  it("is told out of the land", () => {
    const site = { w: 30, d: 20, north: 0, items: [] }
    expect(spills(house(), site)).toBe(false)
    expect(spills(stand(house(), [1, 10]), site)).toBe(true)
  })

  it("looks to the south when the back is to the north", () => {
    expect(facing(0, 0)).toBe(4)
    expect(facing(90, 0)).toBe(6)
  })
})

describe("what the floor above leaves", () => {
  it("is told by room", () => {
    const low = newLevel("RDC", flat())
    const up = newLevel("Étage", [room("u", rectangle(0, 0, 7, 8))])
    const left = uncovered(low, up)
    expect(left.map((u) => [u.room.id, u.area])).toEqual([
      ["b", 15],
      ["c", 9],
    ])
    expect(left[0].boxes).toEqual([{ x0: 7, y0: 0, x1: 10, y1: 5 }])
  })

  it("is everything without a floor above", () => {
    const left = uncovered(newLevel("RDC", flat()), undefined)
    expect(left.reduce((s, u) => s + u.area, 0)).toBe(80)
  })
})

describe("as they are built", () => {
  it("the walls tell the outside, and stop where it does", () => {
    const rooms = normalize([
      room("a", rectangle(0, 0, 4, 4)),
      room("b", rectangle(4, 0, 8, 6)),
    ])
    const shared = wallRuns(rooms, [door({ at: 4, from: 1 })]).filter(
      (r) => r.ax === 1 && r.a[0] === 4
    )
    expect(
      shared.map((r) => [r.a[1], r.b[1], r.out, r.openings.length])
    ).toEqual([
      [0, 4, null, 1],
      [4, 6, [-1, 0], 0],
    ])
    const back = wallRuns(rooms, []).find((r) => r.ax === 0 && r.a[1] === 0)!
    expect([back.out, back.b]).toEqual([
      [0, -1],
      [8, 0],
    ])
  })

  it("a slanted wall looks outside", () => {
    const [r] = wallRuns(
      normalize([
        room("a", [
          [0, 0],
          [4, 0],
          [0, 4],
        ]),
      ]),
      []
    ).filter((x) => x.ax === null)
    expect(r.out!.map((v) => Math.round(v * 10))).toEqual([7, 7])
  })

  it("a device goes against the wall, its back to it", () => {
    const level = newLevel("RDC", flat())
    expect(againstWall(level, [0.3, 2])).toEqual({ x: 0.13, y: 2, rot: 270 })
    expect(againstWall(level, [5.8, 2])).toEqual({ x: 5.92, y: 2, rot: 90 })
    expect(againstWall(level, [3, 0.4])).toEqual({ x: 3, y: 0.13, rot: 0 })
    expect(againstWall(level, [3, 2.5])).toBeNull()
  })

  it("what is let go on a wall goes in the nearest room", () => {
    const level = newLevel("RDC", flat())
    expect(nearestInside(level, [-0.4, 2])).toEqual([0.15, 2])
    expect(nearestInside(level, [3, -0.6])).toEqual([3, 0.15])
    const corner = nearestInside(level, [-0.3, -0.3])!
    expect(level.rooms.some((r) => inside(r.poly, corner))).toBe(true)
    expect(nearestInside(level, [-3, 2])).toBeNull()
  })

  it("a terrace has rails, not along the house", () => {
    const rails = railsOf(
      [{ x0: 7, y0: 0, x1: 10, y1: 5 }],
      [rectangle(0, 0, 7, 8)]
    )
    expect(rails).toHaveLength(3)
    expect(rails.some((r) => r.a[0] === 7 && r.b[0] === 7)).toBe(false)
  })
})

it("a floor that is gone takes its devices", () => {
  const b = newBuilding("Maison", { level: "RDC", room: "Pièce" }, [5, 5])
  const at = { x: 1, y: 1, h: 1, rot: 0 }
  const plan: HomePlan = {
    version: 1,
    site: { w: 30, d: 20, north: 0, items: [] },
    buildings: [b],
    devices: [
      { device_id: 1, level: b.levels[0].id, ...at },
      { device_id: 2, level: "gone", ...at },
      { device_id: 3, ...at },
    ],
  }
  expect(tidy(plan).devices.map((d) => d.device_id)).toEqual([1, 3])
})

it("puts what is added apart from what is there", () => {
  const room = rectangle(0, 0, 4, 3)
  const placed: Point[] = []
  for (let i = 0; i < 6; i++) placed.push(freeSpot(room, placed))
  expect(placed[0]).toEqual([2, 1.5])
  for (const [i, p] of placed.entries()) {
    expect(inside(room, p)).toBe(true)
    for (const q of placed.slice(i + 1))
      expect(Math.hypot(p[0] - q[0], p[1] - q[1])).toBeGreaterThan(0.8)
  }
  // No room left: in the middle all the same.
  expect(freeSpot(rectangle(0, 0, 1, 1), [[0.5, 0.5]], 3)).toEqual([0.5, 0.5])
})
