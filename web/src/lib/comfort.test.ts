import { describe, expect, it } from "vitest"
import type { DeviceView, Installation } from "./api"
import {
  AWAY_WORD,
  ECO_WORD,
  comfortColumns,
  comfortDevices,
  daysRange,
  profileLike,
  setsSomething,
  suggestedProfiles,
} from "./comfort"
import { comfortWeekRules } from "@/components/automations/comfort-week"

const device = (d: Partial<DeviceView>) =>
  ({
    installation_id: null,
    room_id: null,
    state: {},
    traits: [],
    ...d,
  }) as DeviceView

const all = [
  { id: 1, access: "local", zones: [{ modes: ["heating"] }] },
  { id: 2, access: "node", zones: [] },
] as unknown as Installation[]

describe("comfort profiles", () => {
  it("only sets the heating of this home, never another installation's", () => {
    const zone = device({
      id: 1,
      installation_id: 1,
      traits: ["climate.zone@1"],
    })
    const heater = device({ id: 2, room_id: 5, traits: ["climate.heater@1"] })
    const theirs = [
      device({ id: 3, installation_id: 2, traits: ["climate.zone@1"] }),
      device({ id: 4, node_id: 9, traits: ["climate.heater@1"] }),
    ]
    const light = device({ id: 5, traits: ["light@1"] })
    const devices = [zone, heater, ...theirs, light]
    expect(comfortDevices(devices, all)).toEqual([zone, heater])
    expect(comfortDevices(devices, all, 5)).toEqual([heater])
  })

  it("shows the columns the home has a use for", () => {
    const zone = device({ installation_id: 1, traits: ["climate.zone@1"] })
    expect(comfortColumns([zone], all)).toEqual({
      zones: true,
      cools: false,
      heaters: false,
    })
    const heater = device({ traits: ["climate.heater@1"] })
    const columns = comfortColumns([heater], all)
    expect(columns).toEqual({ zones: false, cools: false, heaters: true })
    const proposed = suggestedProfiles(columns)
    expect(proposed.map((p) => p.heater)).toEqual(["comfort", "eco", "frost"])
    expect(proposed.every((p) => p.heat === null && setsSomething(p))).toBe(
      true
    )
  })

  it("finds the profile meant by a recipe, else by its place", () => {
    const named = [{ name: "Absent" }, { name: "Confort" }, { name: "Éco" }]
    expect(profileLike(named, ECO_WORD, 1)?.name).toBe("Éco")
    expect(profileLike(named, AWAY_WORD, 2)?.name).toBe("Absent")
    expect(profileLike([{ name: "A" }], AWAY_WORD, 2)?.name).toBe("A")
    expect(profileLike([], AWAY_WORD, 2)).toBeUndefined()
  })

  it("names the days that follow each other", () => {
    const names = ["lun.", "mar.", "mer.", "jeu.", "ven.", "sam.", "dim."]
    expect(daysRange([1, 2, 3, 4, 5], names)).toBe("Lun. – Ven.")
    expect(daysRange([1, 3], names)).toBe("Lun., Mer.")
    expect(daysRange([7], names)).toBe("Dim.")
  })

  it("makes two rules: one starts the comfort, the other ends it", () => {
    const [comfort, eco] = comfortWeekRules({
      comfort: 1,
      eco: 2,
      morning: ["06:30", "08:30"],
      evening: ["17:30", "22:30"],
      weekend: ["08:00", "23:00"],
      presence: true,
    })
    const times = (r: typeof comfort) =>
      r.triggers.map((w) => (w.kind === "time" ? w.time : null))
    expect(times(comfort)).toEqual(["06:30", "17:30", "08:00"])
    expect(times(eco)).toEqual(["08:30", "22:30", "23:00"])
    expect(comfort.actions).toEqual([
      { kind: "comfort", profile_id: 1, room_id: null },
    ])
    expect(eco.conditions).toEqual([{ kind: "presence", home: true }])
  })
})
