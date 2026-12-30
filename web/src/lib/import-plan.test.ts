import { describe, expect, it } from "vitest"
import type { HomePlan, PlanRoom } from "./home-plan"
import {
  firstPlaces,
  neighbour,
  sameRooms,
  strandedBy,
  withImport,
  withModels,
  type Imported,
  type ImportedLevel,
  type LookOf,
} from "./import-plan"

const room = (id: string, x: number, w: number): PlanRoom => ({
  id,
  name: id,
  poly: [
    [x, 0],
    [x + w, 0],
    [x + w, 6],
    [x, 6],
  ],
  cover: "roof",
})

const plan = (): HomePlan => ({
  version: 1,
  site: { w: 20, d: 15, north: 0, items: [] },
  buildings: [
    {
      id: "b1",
      name: "Maison",
      x: 5,
      y: 4,
      rot: 0,
      roof: "gable",
      ground: 1,
      levels: ["cellar", "low", "high"].map((id) => ({
        id,
        name: id,
        h: 2.5,
        slab: 0.3,
        rooms: [room(`${id}-room`, 0, 8)],
        openings: [],
        items: [{ id: `${id}-item`, kind: "sofa", x: 1, y: 1, rot: 0 }],
      })),
    },
  ],
  devices: [],
})

const level = (
  place: string,
  model: string,
  more: Partial<ImportedLevel> = {}
): ImportedLevel => ({
  place,
  name: model,
  h: 2.6,
  slab: null,
  rooms: [room("r", 0, 9)],
  model,
  furnished: false,
  ...more,
})

const from = (
  levels: ImportedLevel[],
  more: Partial<Imported> = {}
): Imported => ({
  building: "b1",
  name: "Atelier",
  rot: 0,
  ground: 0,
  levels,
  ...more,
})

describe("the floors of a file in the plan", () => {
  it("go first on those of the same rank", () => {
    const [b] = plan().buildings
    expect(firstPlaces(b, 2, 0)).toEqual(["low", "high"])
    expect(firstPlaces(b, 3, 0)).toEqual(["low", "high", "new"])
    expect(firstPlaces(b, 1, 0)).toEqual(["low"])
    expect(firstPlaces(b, 1, 0, "at:3")).toEqual(["at:3"])
    expect(firstPlaces(null, 2, 0)).toEqual(["new", "new"])
  })

  it("line up with the floor replaced, or the one next to them", () => {
    const [b] = plan().buildings
    expect(neighbour(b, ["high"])?.id).toBe("high")
    expect(neighbour(b, ["at:3"])?.id).toBe("high")
    expect(neighbour(b, ["at:0"])?.id).toBe("cellar")
    expect(neighbour(null, ["new"])).toBeNull()
  })

  it("replace the drawn ones, which keep their name and, without any in the file, their furniture", () => {
    const next = withImport(
      plan(),
      from([level("low", "m1"), level("high", "m2", { furnished: true })])
    )
    const [b] = next.buildings
    expect(b.levels.map((l) => l.model)).toEqual([undefined, "m1", "m2"])
    expect(b.levels.map((l) => l.name)).toEqual(["cellar", "low", "high"])
    expect(b.levels.map((l) => l.items.length)).toEqual([1, 1, 0])
    expect(b.levels[1].slab).toBe(0.3)
    expect(b.ground).toBe(1)
  })

  it("go between two floors, the ground staying the same one", () => {
    const under = withImport(plan(), from([level("at:0", "m1")]))
    expect(under.buildings[0].levels.map((l) => l.name)).toEqual([
      "m1",
      "cellar",
      "low",
      "high",
    ])
    expect(under.buildings[0].ground).toBe(2)
    const over = withImport(
      plan(),
      from([level("high", "m1"), level("new", "m2"), level("none", "m3")])
    )
    expect(over.buildings[0].levels.map((l) => l.model)).toEqual([
      undefined,
      undefined,
      "m1",
      "m2",
    ])
  })

  it("make a building of their own, beside the others and on the land", () => {
    const next = withImport(
      plan(),
      from([level("new", "m1"), level("new", "m2")], {
        building: null,
        ground: 1,
      })
    )
    const [old, own] = next.buildings
    expect(old).toEqual(plan().buildings[0])
    expect([own.name, own.ground, own.levels.length]).toEqual(["Atelier", 1, 2])
    expect(own.x).toBeGreaterThanOrEqual(13)
    expect(own.x + 9).toBeLessThanOrEqual(next.site.w)
  })

  it("make the land as large as what the file draws around them", () => {
    const land = { x0: -4, y0: -3, x1: 24, y1: 26 }
    const model = [level("new", "m1")]
    const empty = { ...plan(), buildings: [] }
    const alone = withImport(empty, from(model, { building: null, land }))
    expect([alone.site.w, alone.site.d]).toEqual([28, 29])
    expect([alone.buildings[0].x, alone.buildings[0].y]).toEqual([4, 3])
    // On the land of others, all that is there moves together.
    const near = plan()
    near.site.items = [{ id: "tree", kind: "tree", x: 1, y: 1, rot: 0 }]
    const next = withImport(
      near,
      from([level("low", "m1")], { land: { x0: -7, y0: 0, x1: 10, y1: 6 } })
    )
    expect(next.site).toMatchObject({ w: 22, d: 15 })
    expect(next.site.items[0]).toMatchObject({ x: 3, y: 1 })
    expect(next.buildings[0]).toMatchObject({ x: 7, y: 4 })
  })

  it("know the rooms drawn at the same place", () => {
    const drawn = [room("living", 0, 5), room("kitchen", 5, 3)]
    const found = [room("a", 5.1, 2.8), room("b", 0.2, 4.7), room("c", 9, 3)]
    expect(
      sameRooms(
        drawn,
        found.map((r) => r.poly)
      ).map((r) => r?.id)
    ).toEqual(["kitchen", "living", undefined])
  })
})

describe("a file imported again", () => {
  // By model: a lamp, two chairs of the same size, and what has no name.
  const kinds: Record<string, [string, number][]> = {
    old: [
      ["Lamp", 0.4],
      ["Chair", 0.5],
      ["Chair", 0.5],
      ["", 0.9],
    ],
    new: [
      ["", 0.9],
      ["Chair", 0.5],
      ["Chair", 0.52],
      ["Lamp", 0.4],
    ],
  }
  const look: LookOf = (model, kind) => {
    const [name, w] = kinds[model ?? ""]?.[Number(kind.slice(6))] ?? []
    return name === undefined || !w ? null : { name, size: [w, 1, w] }
  }
  const piece = (n: number, x: number, device_id?: number) => ({
    id: `p${n}`,
    kind: `piece-${n}`,
    x,
    y: 1,
    rot: 0,
    ...(device_id !== undefined && { device_id }),
  })
  const before = (): HomePlan => {
    const p = plan()
    const [, low] = p.buildings[0].levels
    low.model = "old"
    low.items = [
      ...low.items,
      piece(0, 1, 10),
      piece(1, 3, 11),
      piece(2, 5),
      piece(3, 7, 12),
    ]
    p.devices = [
      { device_id: 20, level: "low", x: 7.5, y: 3, h: 1, rot: 0 },
      { device_id: 21, level: "low", x: 1, y: 1, h: 1, rot: 0 },
      { device_id: 22, x: 1, y: 1, h: 1, rot: 0 },
    ]
    p.buildings[0].levels[1].items.find((i) => i.device_id === 12)!.aim = "down"
    return p
  }
  const again = (xs: number[], more: Partial<ImportedLevel> = {}) =>
    withImport(
      before(),
      from([
        level("low", "new", {
          furnished: true,
          items: xs.map((x, n) => piece(n, x)),
          ...more,
        }),
      ]),
      look
    )

  it("keeps the devices on the same furniture, and what was put by hand", () => {
    // The file has them in another order, a little further.
    const { items } = again([7.2, 5.1, 3.1, 1.4]).buildings[0].levels[1]
    expect(items.map((i) => i.device_id)).toEqual([
      12,
      undefined,
      11,
      10,
      undefined,
    ])
    expect(items.map((i) => i.aim)).toEqual([
      "down",
      ...Array(4).fill(undefined),
    ])
    expect(items.at(-1)!.kind).toBe("sofa")
    expect(strandedBy(before(), again([7.2, 5.1, 3.1, 1.4]))).toEqual([])
  })

  it("keeps them once its models have the ids of the server", () => {
    const next = again([7.2, 5.1, 3.1, 1.4])
    const [low, sent] = [
      next,
      withModels(next, new Map([["new", "sent"]])),
    ].map((p) => p.buildings[0].levels[1])
    expect(sent).toEqual({ ...low, model: "sent" })
  })

  it("tells the devices whose furniture is gone, or that are out of the home", () => {
    // What has no name is too far to be the same, and the home is smaller.
    const next = again([4, 5, 3, 1], { rooms: [room("r", 0, 6)] })
    expect(next.devices).toEqual(before().devices)
    expect(strandedBy(before(), next)).toEqual([
      { device_id: 12, why: "furniture" },
      { device_id: 20, why: "outside" },
    ])
  })
})
