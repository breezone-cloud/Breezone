import { describe, expect, it } from "vitest"
import type { DeviceView, EnergyLive } from "@/lib/api"
import { rectangle, type HomePlan, type PlanRoom } from "@/lib/home-plan"
import {
  energyLayout,
  homeEnergy,
  Ways,
  type FlowId,
  type Place,
} from "./home-energy"

const device = (id: number, traits: string[], state = {}, more = {}) =>
  ({
    id,
    name: `d${id}`,
    kind: "switch",
    traits: traits.map((t) => `${t}@1`),
    room_id: null,
    available: true,
    state,
    ...more,
  }) as unknown as DeviceView

const room = (
  id: string,
  room_id: number,
  x0: number,
  x1: number
): PlanRoom => ({
  id,
  name: id,
  room_id,
  poly: rectangle(x0, 0, x1, 6),
  cover: "roof",
})

const plan: HomePlan = {
  version: 1,
  site: {
    w: 30,
    d: 24,
    north: 0,
    items: [{ id: "car", kind: "car", x: 4, y: 3, rot: 0, device_id: 9 }],
  },
  buildings: [
    {
      id: "b",
      name: "Maison",
      x: 10,
      y: 8,
      rot: 0,
      roof: "gable",
      ground: 0,
      levels: [
        {
          id: "l",
          name: "Bas",
          h: 2.5,
          slab: 0.2,
          rooms: [room("living", 1, 0, 6), room("kitchen", 2, 6, 10)],
          openings: [],
          items: [],
        },
      ],
    },
  ],
  devices: [{ device_id: 5, level: "l", x: 8, y: 3, h: 1, rot: 0 }],
}

const live = (more: Partial<EnergyLive> = {}): EnergyLive => ({
  grid: 300,
  solar: null,
  battery: null,
  home: 300,
  roles: { grid: true, solar: false, battery: false, consumption: true },
  consumers: [],
  other: null,
  ...more,
})

const use = (
  name: string,
  device_id: number | null,
  room_id: number | null,
  power: number,
  measured_at?: number
) => ({ name, device_id, room_id, power, measured_at })

describe("what the home uses", () => {
  it("puts each measure in its room", () => {
    const consumers = [
      use("Salon", null, 1, 100),
      use("Four", 5, null, 540),
      use("Lampe", 6, null, 20),
      use("Ailleurs", null, 77, 5),
      use("En retard", 5, null, 900, 1),
    ]
    const e = homeEnergy(plan, live({ consumers }), [
      device(5, []),
      device(6, [], {}, { room_id: 1 }),
    ])!
    expect([...e.rooms]).toEqual([
      ["living", 120],
      ["kitchen", 540],
    ])
    expect(e.uses.map((u) => [u.name, u.room])).toEqual([
      ["Salon", "living"],
      ["Four", "kitchen"],
      ["Lampe", "living"],
      ["Ailleurs", null],
    ])
    expect(e.power).toEqual({ grid: 300, home: 300 })
  })

  it("says nothing without a figure", () => {
    expect(homeEnergy(plan, live({ grid: null, home: null }), [])).toBeNull()
    expect(homeEnergy(plan, undefined, [])).toBeNull()
  })

  it("adds the chargers and reads the battery", () => {
    const e = homeEnergy(plan, live({ battery: -200 }), [
      device(9, ["ev.charger"], { status: "charging", power: 2300 }),
      device(3, ["energy.battery"], { soc: 72 }),
      device(4, ["ev.charger"], { power: 999 }, { available: false }),
    ])
    expect(e).toMatchObject({
      soc: 72,
      plugged: true,
      power: { car: 2300, battery: -200 },
    })
  })

  it("leaves out what another server shares", () => {
    const e = homeEnergy(plan, live(), [
      device(3, ["energy.battery"], { soc: 80 }),
      device(4, ["energy.battery"], { soc: 20 }, { node_id: 7 }),
      device(9, ["ev.charger"], { power: 7000 }, { node_id: 7 }),
    ])!
    expect(e.soc).toBe(80)
    expect(e.plugged).toBe(false)
    expect(e.power).not.toHaveProperty("car")
  })
})

describe("the lines on the land", () => {
  const all = new Set<FlowId>(["solar", "grid", "battery", "car"])
  const charger = [device(9, ["ev.charger"])]
  const flat = (p: Place) => [p[0], p[2]] as [number, number]

  it.each([0, 30, 135])("go around the house, turned by %i°", (rot) => {
    const b = { ...plan.buildings[0], x: 15, y: 12, rot }
    const turned = { ...plan, buildings: [b] }
    const layout = energyLayout(turned, charger, all)!
    const ways = new Ways(turned)
    expect(Object.keys(layout.paths).sort()).toEqual([
      "battery",
      "car",
      "grid",
      "solar",
    ])
    for (const id of ["grid", "car"] as const) {
      // What is on the ground, past the foot of the wall.
      const way = layout.paths[id]!.filter((p) => p[1] < 0)
        .map(flat)
        .filter((p) => !ways.blocked(p))
      expect(way.length).toBeGreaterThan(1)
      way
        .slice(1)
        .forEach((p, i) => expect(ways.straight(way[i], p), id).toBe(true))
    }
  })

  it("stop before the car, wherever it is around the house", () => {
    // The house goes from (10, 8) to (20, 14).
    const spots: [number, number][] = []
    for (let x = 7; x <= 23; x += 0.5) spots.push([x, 5.5], [x, 16.5])
    for (let y = 6; y <= 16; y += 0.5) spots.push([7.5, y], [22.5, y])
    for (const [x, y] of spots) {
      const items = [{ ...plan.site.items[0], x, y }]
      const at = { ...plan, site: { ...plan.site, items } }
      const [ex, ey] = flat(energyLayout(at, charger, all)!.paths.car!.at(-1)!)
      expect(Math.hypot(ex - x, ey - y), `${x}, ${y}`).toBeCloseTo(1.2)
    }
  })

  it("end apart on the meter", () => {
    const { paths } = energyLayout(plan, charger, all)!
    const ends = [
      paths.solar!.at(-1)!,
      paths.grid!.at(-1)!,
      paths.battery![0],
      paths.car![0],
    ]
    ends.forEach((a, i) =>
      ends
        .slice(i + 1)
        .forEach((b) =>
          expect(
            Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2])
          ).toBeGreaterThan(0.2)
        )
    )
  })

  it("start from the sunny slope", () => {
    const panels = (north: number) =>
      energyLayout({ ...plan, site: { ...plan.site, north } }, charger, all)!
        .panels!
    expect(panels(0).rot).toBeCloseTo(0)
    expect(Math.abs(panels(180).rot)).toBeCloseTo(180)
  })

  it("use the meter and the panels put on the land", () => {
    const items = [
      ...plan.site.items,
      { id: "m", kind: "meter", x: 20, y: 22, rot: 180 },
      { id: "s", kind: "solar_panels", x: 25, y: 5, rot: 0 },
    ]
    const site = { ...plan.site, items }
    const layout = energyLayout({ ...plan, site }, charger, all)!
    expect(layout.meter).toMatchObject({ at: [20, 22], own: true })
    expect(layout.panels).toBeUndefined()
    expect(flat(layout.paths.solar![0])).toEqual([25, 5])
  })
})
