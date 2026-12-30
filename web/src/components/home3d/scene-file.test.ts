import { beforeAll, describe, expect, it, vi } from "vitest"
import { rectangle, type HomePlan, type PlanRoom } from "@/lib/home-plan"
import kit from "../../../public/models/kenney.json?raw"
import { blocks } from "@/lib/model-walls"
import { loadKit } from "./kit"
import { showModel } from "./level-models"
import { sceneFile, sceneKey } from "./scene-file"

const room = (
  id: string,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  more: Partial<PlanRoom> = {}
): PlanRoom => ({
  id,
  name: `Nom de ${id}`,
  poly: rectangle(x0, y0, x1, y1),
  cover: "roof",
  ...more,
})

const plan: HomePlan = {
  version: 1,
  site: {
    w: 26,
    d: 20,
    north: 20,
    items: [
      { id: "t1", kind: "tree", x: 3, y: 4, rot: 0 },
      { id: "car", kind: "car", x: 21, y: 15, rot: 90, device_id: 77 },
    ],
  },
  buildings: [
    {
      id: "b1",
      name: "Maison d’essai",
      x: 7,
      y: 5,
      rot: 0,
      roof: "gable",
      ground: 0,
      levels: [
        {
          id: "l0",
          name: "Bas",
          h: 2.5,
          slab: 0.2,
          rooms: [
            room("living", 0, 0, 6, 5, { room_id: 41 }),
            room("kitchen", 6, 0, 10, 5, { floor: "tile" }),
            room("terrace", 0, 5, 10, 8, {
              out: true,
              floor: "deck",
              cover: "open",
            }),
          ],
          openings: [
            { id: "o1", kind: "door", axis: "y", at: 6, from: 2, w: 0.9 },
            {
              id: "o2",
              kind: "window",
              axis: "x",
              at: 5,
              from: 1,
              w: 2.4,
              full: true,
            },
            { id: "o3", kind: "window", axis: "x", at: 0, from: 7, w: 1.2 },
          ],
          items: [
            { id: "i1", kind: "sofa", x: 2, y: 1, rot: 0 },
            { id: "i2", kind: "table", x: 8, y: 2.5, rot: 0 },
            {
              id: "pot",
              kind: "k-pottedPlant",
              x: 5,
              y: 1,
              rot: 0,
              device_id: 78,
            },
          ],
        },
        {
          id: "l1",
          name: "Haut",
          h: 2.4,
          slab: 0.2,
          rooms: [room("bed", 0, 0, 10, 5)],
          openings: [
            { id: "o4", kind: "window", axis: "x", at: 5, from: 4, w: 1.4 },
          ],
          items: [{ id: "i3", kind: "bed", x: 3, y: 2, rot: 0 }],
        },
      ],
    },
  ],
  devices: [{ device_id: 79, level: "l0", x: 1, y: 1, h: 2.4, rot: 0 }],
}

type Node = {
  mesh: number
  translation: number[]
  scale: number[]
  extras: Record<string, unknown> & { frame: string; kind: string }
}
type Described = {
  asset: {
    extras: {
      energy: { paths: object; labels: object }
      rooms: { id: string }[]
      items: { id: string; lo: number[]; hi: number[] }[]
    }
  }
  nodes: Node[]
  meshes: {
    primitives: { attributes: Record<string, number>; indices: number }[]
  }[]
  accessors: { count: number; bufferView: number; componentType: number }[]
  bufferViews: { byteOffset: number; byteLength: number }[]
  buffers: { byteLength: number }[]
}

let file: Uint8Array<ArrayBuffer>
let made: Described

beforeAll(async () => {
  vi.stubGlobal("fetch", () => Promise.resolve(new Response(kit)))
  const drawing = new Proxy(
    {},
    { get: () => () => ({ addColorStop() {} }), set: () => true }
  )
  vi.stubGlobal("document", {
    baseURI: "http://localhost/",
    createElement: () => ({ getContext: () => drawing }),
  })
  await loadKit()
  file = await sceneFile(plan)
  const words = new DataView(file.buffer)
  expect([words.getUint32(0, true), words.getUint32(8, true)]).toEqual([
    0x46546c67,
    file.length,
  ])
  made = JSON.parse(
    new TextDecoder().decode(file.subarray(20, 20 + words.getUint32(12, true)))
  ) as Described
})

const having = (test: (e: Node["extras"]) => unknown) =>
  made.nodes.filter((n) => test(n.extras))

describe("the file of the home", () => {
  it("holds neither the names nor the devices", () => {
    const text = new TextDecoder("latin1").decode(file)
    for (const word of ["Maison", "Nom de", "device", "Bas"])
      expect(text).not.toContain(word)
    expect(JSON.stringify(made)).not.toMatch(/\b(77|78|79)\b.*device/)
  })

  it("says where each part goes", () => {
    const frames = new Set(made.nodes.map((n) => n.extras.frame))
    expect(frames).toEqual(
      new Set(["site", "b1", "l0", "l1", "roof-b1", "energy"])
    )
    expect(having((e) => e.part === "open").length).toBeGreaterThan(0)
    expect(having((e) => e.part === "plain").length).toBeGreaterThan(0)
    expect(
      having((e) => e.part === "gable" && e.frame === "roof-b1").length
    ).toBe(1)
    const walls = having((e) => e.wall).map((n) =>
      JSON.stringify((n.extras.wall as { out: number[] }).out)
    )
    expect(new Set(walls).size).toBe(4)
    expect(having((e) => e.kind === "halo" && e.room === "living").length).toBe(
      1
    )
    expect(made.asset.extras.rooms.map((r) => r.id).sort()).toEqual([
      "bed",
      "kitchen",
      "living",
      "site",
      "terrace",
    ])
  })

  it("holds what the energy is drawn with", () => {
    const parts = having((e) => e.frame === "energy").map((n) => n.extras.part)
    expect(new Set(parts)).toEqual(
      new Set(["meter", "battery", "panels", "charge"])
    )
    const { paths, labels } = made.asset.extras.energy
    expect(Object.keys(paths).sort()).toEqual([
      "battery",
      "car",
      "grid",
      "solar",
    ])
    expect(Object.keys(labels)).toContain("home")
  })

  it("says what the weather reaches", () => {
    const under = (frame: string) =>
      having((e) => e.weather && e.frame === frame).length
    expect(under("site")).toBeGreaterThan(0)
    expect(under("roof-b1")).toBeGreaterThan(0)
    expect(having((e) => e.weather && e.wall).length).toBe(0)
  })

  it("keeps apart the furniture that shows a device", () => {
    expect(new Set(having((e) => e.item).map((n) => n.extras.item))).toEqual(
      new Set(["car", "pot"])
    )
    const pot = made.asset.extras.items.find((i) => i.id === "pot")!
    expect(pot.lo[0]).toBeLessThan(5)
    expect(pot.hi[0]).toBeGreaterThan(5)
    expect(pot.hi[1]).toBeGreaterThan(0.3)
  })

  it("points inside its bytes", () => {
    const total = made.buffers[0].byteLength
    for (const v of made.bufferViews)
      expect(v.byteOffset + v.byteLength).toBeLessThanOrEqual(total)
    for (const { primitives } of made.meshes)
      for (const p of primitives) {
        const count = made.accessors[p.attributes.POSITION].count
        const index = made.accessors[p.indices]
        const view = made.bufferViews[index.bufferView]
        const start = file.length - total + view.byteOffset
        const all =
          index.componentType === 5123
            ? new Uint16Array(file.buffer, start, index.count)
            : new Uint32Array(file.buffer, start, index.count)
        expect(Math.max(...Array.from(all as ArrayLike<number>))).toBeLessThan(
          count
        )
      }
  })
})

describe("the file of an imported home", () => {
  it("opens its floors, and the apps of before leave it aside", async () => {
    const level = plan.buildings[0].levels[1]
    const box = (x0: number, y0: number, x1: number, y1: number) => ({
      ...blocks([{ x0, y0, x1, y1, z0: 0, z1: 2.4 }], "#ffffff"),
      solid: true,
    })
    showModel("m", {
      shell: [
        box(-0.2, -0.2, 10.2, 0),
        box(-0.2, 5, 10.2, 5.2),
        box(-0.2, 0, 0, 5),
        box(10, 0, 10.2, 5),
      ],
      furniture: [],
      roof: [],
      land: [],
      pieces: [
        { name: "Armoire", at: [2, 0.4], parts: [box(-1, -0.3, 1, 0.3)] },
        { name: "Colonne", at: [5, 2.5], parts: [box(-0.3, -0.3, 0.3, 0.3)] },
      ],
    })
    const items = [
      { id: "p0", kind: "piece-0", x: 2, y: 0.4, rot: 0 },
      { id: "p1", kind: "piece-1", x: 5, y: 2.5, rot: 0 },
    ]
    const own = { ...level, model: "m", openings: [], items }
    const bytes = await sceneFile({
      ...plan,
      buildings: [{ ...plan.buildings[0], levels: [own] }],
    })
    const words = new DataView(bytes.buffer)
    const { nodes } = JSON.parse(
      new TextDecoder().decode(
        bytes.subarray(20, 20 + words.getUint32(12, true))
      )
    ) as Described
    type Opens = { as: string; out?: number[] }
    const parts = nodes.flatMap(({ extras }) =>
      extras.cutaway ? [{ ...extras, ...(extras.cutaway as Opens) }] : []
    )
    const ways = (as: string) =>
      new Set(parts.filter((p) => p.as === as).map((p) => p.out?.join()))
    expect(ways("up")).toEqual(new Set(["0,-1", "0,1", "-1,0", "1,0"]))
    // The wardrobe with its wall, the column with none.
    expect(ways("whole")).toEqual(new Set(["0,-1", undefined]))
    expect(ways("down").has(undefined)).toBe(true)
    for (const p of parts)
      expect((p as { part?: string }).part).toBe(
        p.as === "whole" ? undefined : "plain"
      )
  })
})

describe("the key of the file", () => {
  it("changes with what is drawn, not with the names or the devices", () => {
    const key = sceneKey(plan)
    const same = structuredClone(plan)
    same.buildings[0].name = "Autre"
    same.buildings[0].levels[0].rooms[0].name = "Séjour"
    same.devices = []
    same.site.items[1].device_id = 5
    same.site.items[1].aim = "down"
    expect(sceneKey(same)).toBe(key)
    const other = structuredClone(plan)
    other.buildings[0].levels[0].items[0].x = 3
    expect(sceneKey(other)).not.toBe(key)
    // The lines of the energy follow the building.
    const moved = structuredClone(plan)
    moved.buildings[0].x = 9
    expect(sceneKey(moved)).not.toBe(key)
    // Shown apart once it has a device.
    const linked = structuredClone(plan)
    linked.buildings[0].levels[0].items[0].device_id = 6
    expect(sceneKey(linked)).not.toBe(key)
  })
})
