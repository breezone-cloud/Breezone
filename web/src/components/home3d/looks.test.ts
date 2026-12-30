import { describe, expect, it } from "vitest"
import type { DeviceView } from "@/lib/api"
import { linkedItems, type HomePlan } from "@/lib/home-plan"
import { aimOf, firstHeight, guessLook, liveLook, looksFor } from "./looks"

const charger = (state: object, available = true) =>
  ({
    id: 4,
    kind: "charger",
    traits: ["ev.charger@1"],
    available,
    state,
  }) as unknown as DeviceView

describe("a car linked to a charger", () => {
  it("shows what the charger does", () => {
    const of = (state: object) => liveLook(charger(state)).charge
    expect(of({ status: "charging", vehicle: true })).toBe("charging")
    expect(of({ status: "charging", vehicle: true, paused: true })).toBe(
      "paused"
    )
    expect(of({ status: "plugged" })).toBe("plugged")
    expect(of({ status: "fault" })).toBe("fault")
    expect(of({ status: "available" })).toBe("available")
  })

  it("shows nothing of a charger out of reach, nor of another device", () => {
    const gone = liveLook(charger({ status: "charging" }, false))
    expect([gone.charge, gone.on]).toEqual([undefined, false])
    const plug = { ...charger({ on: true }), traits: ["switch.relay@1"] }
    expect(liveLook(plug).charge).toBeUndefined()
  })
})

it("the furniture that shows a device is found on the land and on each floor", () => {
  const item = (id: string, device_id?: number) => ({
    id,
    kind: "car",
    x: 1,
    y: 1,
    rot: 0,
    device_id,
  })
  const plan = {
    site: { items: [item("a", 4), item("b")] },
    buildings: [{ levels: [{ id: "l1", items: [item("c", 5)] }] }],
  } as unknown as HomePlan
  expect(
    linkedItems(plan).map((x) => [x.item.id, x.level, x.device_id])
  ).toEqual([
    ["a", undefined, 4],
    ["c", "l1", 5],
  ])
})

it("a climate zone is a wall unit, or a vent once chosen", () => {
  const zone = {
    ...charger({ on: true, mode: "cooling" }),
    kind: "climate.zone",
    traits: ["climate.zone@1"],
  }
  expect(guessLook(zone)).toBe("ac")
  const offered = looksFor(zone).map((l) => l.id)
  expect(offered).toEqual(expect.arrayContaining(["ac_vent", "ac_ceiling"]))
  expect(liveLook(zone, { look: "ac_ceiling" })).toMatchObject({
    look: "ac_ceiling",
    on: true,
    mode: "cool",
  })
  expect(firstHeight("ac_ceiling", 2.5)).toBeCloseTo(2.46)
})

it("the air and the light go the usual way until another one is chosen", () => {
  expect(aimOf("ac_ceiling")?.id).toBe("sides")
  expect(aimOf("ac_vent", "left")?.ways[0][0]).toBeLessThan(0)
  expect(aimOf("wall_lamp")?.ways).toEqual([])
  expect(aimOf("wall_lamp", "up")?.ways).toEqual([[0, 1, 0]])
  // Of another look: forgotten.
  expect(aimOf("ac", "up")?.id).toBe("front")
  expect(aimOf("tv", "up")).toBeUndefined()
})
