import { describe, expect, it } from "vitest"
import type { AutomationStep, RoutineAction } from "@/lib/api"
import { drivenTypes, goneDevices, ruleDevices } from "./automation-devices"

const rule = {
  triggers: [
    {
      kind: "sun" as const,
      event: "sunset" as const,
      offset_minutes: 15,
      days: [],
    },
    { kind: "button" as const, device_id: 7 },
  ],
  conditions: [
    {
      kind: "group" as const,
      match: "any" as const,
      conditions: [
        { kind: "state" as const, device_id: 3, field: "on", value: true },
        {
          kind: "measure" as const,
          measure: { kind: "device" as const, device_id: 4, field: "power" },
          op: "above" as const,
          value: 10,
        },
      ],
    },
  ],
  actions: [
    {
      kind: "device" as const,
      device_id: 1,
      trait: "cover",
      action: "close",
      params: {},
    },
    {
      kind: "device" as const,
      device_id: 12384,
      trait: "cover",
      action: "close",
      params: {},
    },
    { kind: "scene" as const, routine_id: 9 },
  ],
  else: [
    {
      kind: "wait_until" as const,
      condition: {
        kind: "state" as const,
        device_id: 5,
        field: "on",
        value: false,
      },
      for_seconds: 0,
      timeout_seconds: 60,
      on_timeout: "continue" as const,
    },
  ],
  over: [{ kind: "surplus" as const, device_id: 6, enabled: false }],
}

describe("ruleDevices", () => {
  it("finds the devices of triggers, conditions and every list of steps", () => {
    expect(ruleDevices(rule).sort((a, b) => a - b)).toEqual([
      1, 3, 4, 5, 6, 7, 12384,
    ])
  })
})

describe("drivenTypes", () => {
  const device = (
    id: number,
    trait: string,
    installation_id: number | null = null,
    room_id: number | null = null
  ) => ({ id, kind: "", traits: [trait], installation_id, room_id })
  const home = [
    device(1, "cover.position@1"),
    device(3, "light@1", null, 2),
    device(4, "energy.meter@1"),
    device(6, "switch.relay@1"),
    device(20, "climate.zone@1", 1, 2),
  ]
  const charger = device(8, "ev.charger@1")
  const scenes: Record<number, RoutineAction[]> = {
    9: [{ device_id: 8, trait: "ev.charger", action: "set", params: {} }],
    10: [{ installation_id: 1, system_id: 1, zone_id: 2, on: true }],
  }
  const typesOf = (r: Parameters<typeof drivenTypes>[0], devices = home) =>
    [...drivenTypes(r, devices, (id) => scenes[id] ?? [])].sort()
  const only = (...actions: AutomationStep[]) => ({
    triggers: [],
    conditions: [],
    actions,
  })
  const lights = (room_id: number | null) => ({
    kind: "group" as const,
    device_type: "light",
    room_id,
    trait: "light",
    action: "set",
    params: {},
  })
  const comfort = (room_id: number | null) => ({
    kind: "comfort" as const,
    profile_id: null,
    room_id,
  })

  it("names what is driven, scenes included, not what is only read or gone", () => {
    expect(typesOf(rule, [...home, charger])).toEqual([
      "charger",
      "shutter",
      "switch",
    ])
  })

  it("knows the zones of a scene, the groups and the comfort profiles", () => {
    expect(typesOf(only({ kind: "scene", routine_id: 10 }))).toEqual([
      "climate",
    ])
    expect(typesOf(only(lights(2), comfort(2)))).toEqual(["climate", "light"])
    expect(typesOf(only(lights(5), comfort(5)))).toEqual([])
    expect(typesOf(only({ kind: "notify", message: "x" }))).toEqual([])
  })

  it("leaves out what a rule drives in another installation", () => {
    // The charger and the zones of installation 1 are not those of the home shown.
    const other = [device(3, "light@1"), device(30, "switch.relay@1", 2)]
    expect(typesOf(rule, home)).toEqual(["shutter", "switch"])
    expect(
      typesOf(
        only(
          { kind: "scene", routine_id: 9 },
          { kind: "scene", routine_id: 10 },
          comfort(null),
          lights(null)
        ),
        other
      )
    ).toEqual(["light"])
  })
})

describe("goneDevices", () => {
  it("names the devices that no longer exist, once", () => {
    const known = new Set([1, 3, 4, 5, 6, 7])
    expect(
      goneDevices(
        { ...rule, actions: [...rule.actions, rule.actions[1]] },
        known
      )
    ).toEqual([12384])
  })

  it("names none once the step on the deleted device is removed", () => {
    const known = new Set([1, 3, 4, 5, 6, 7])
    expect(goneDevices({ ...rule, actions: [rule.actions[0]] }, known)).toEqual(
      []
    )
  })
})
