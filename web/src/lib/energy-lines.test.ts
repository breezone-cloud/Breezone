import { describe, expect, it } from "vitest"
import type { DeviceView, Installation } from "@/lib/api"
import {
  choiceOf,
  inputOf,
  lineStatus,
  measurable,
  suggestion,
  untracked,
} from "@/lib/energy-lines"
import { ofThisServer } from "@/lib/selected-installation"

function device(
  id: number,
  name: string,
  kind: string,
  traits: string[],
  more: Partial<DeviceView> = {}
): DeviceView {
  return {
    id,
    kind,
    traits,
    source: "shelly",
    source_id: 1,
    installation_id: null,
    reference: `ref${id}`,
    name,
    room_id: null,
    role: null,
    measures: { device_id: null, room_id: null, label: null },
    position: 0,
    available: true,
    state: {},
    can_control: true,
    usage: null,
    keep_on: false,
    auto_off: null,
    favorite: false,
    apart: false,
    ...more,
  }
}

const line = (id: number, name: string, more: Partial<DeviceView> = {}) =>
  device(id, name, "energy.power", ["energy.power@1", "energy.meter@1"], more)
const charger = device(10, "Borne de recharge", "ev.charger", [
  "ev.charger@1",
  "energy.power@1",
])
const inverter = device(11, "Hoymiles", "solar.inverter", [
  "solar.inverter@1",
  "energy.power@1",
])
const lamp = device(12, "Lampe", "light", ["light@1"])

describe("the lines of a meter", () => {
  it("say what they measure in one answer, and save it back", () => {
    const cases: [Partial<DeviceView>, string][] = [
      [{ role: null }, "none"],
      [{ role: "grid" }, "grid"],
      [{ role: "grid_backup" }, "grid_backup"],
      [{ role: "battery" }, "battery"],
      [{ role: "solar" }, "solar"],
      [
        {
          role: "solar",
          measures: { device_id: 11, room_id: null, label: null },
        },
        "solar:11",
      ],
      [{ role: "consumption" }, "other"],
      [
        {
          role: "consumption",
          measures: { device_id: 10, room_id: null, label: null },
        },
        "d:10",
      ],
      [
        {
          role: "consumption",
          measures: { device_id: null, room_id: 3, label: null },
        },
        "r:3",
      ],
    ]
    for (const [more, choice] of cases) {
      const d = line(1, "Ligne", more)
      expect(choiceOf(d)).toBe(choice)
      const saved = inputOf(choice)
      expect(saved.role).toBe(d.role)
      expect(saved.measures_device_id).toBe(d.measures.device_id)
      expect(saved.measures_room_id).toBe(d.measures.room_id)
    }
  })

  it("suggest the device that bears their name, accents and case aside", () => {
    const l = line(1, "borne de RECHARGE ")
    expect(suggestion(l, [l, charger, lamp])?.id).toBe(10)
    // Not once it is what the line measures, nor an inverter or another line.
    const linked = line(1, "Borne de recharge", {
      role: "consumption",
      measures: { device_id: 10, room_id: null, label: null },
    })
    expect(suggestion(linked, [linked, charger])).toBeUndefined()
    expect(suggestion(line(1, "Hoymiles"), [inverter])).toBeUndefined()
    expect(suggestion(line(1, "Four"), [line(2, "Four")])).toBeUndefined()
    expect(
      measurable(l, [l, charger, inverter, lamp, line(2, "Four")]).map(
        (d) => d.id
      )
    ).toEqual([10, 12])
  })

  it("tell where they show on the energy page", () => {
    const l = line(1, "Borne de recharge", {
      role: "consumption",
      measures: { device_id: 10, room_id: null, label: null },
    })
    const s = lineStatus(l, [l, charger], [])
    expect(s.shown).toBe(true)
    expect(s.text).toContain("Borne de recharge")
    expect(s.note).toBeDefined()
    expect(lineStatus(line(2, "Four"), [], []).shown).toBe(false)
  })

  it("left out of the energy page are those of this server's meters only", () => {
    const all: Installation[] = [
      { id: 1, access: "local" } as Installation,
      { id: 2, access: "node" } as Installation,
    ]
    const devices = [
      line(1, "Four"),
      line(2, "Clim", { role: "consumption" }),
      line(3, "Hors ligne", { available: false }),
      line(4, "Four du chalet", { installation_id: 2 }),
      line(5, "Four d'un autre serveur", { node_id: 7 } as Partial<DeviceView>),
      charger,
      inverter,
    ]
    const ours = devices.filter((d) => ofThisServer(d, all))
    expect(untracked(ours).map((d) => d.id)).toEqual([1])
  })
})
