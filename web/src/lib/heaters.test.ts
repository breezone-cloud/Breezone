import { describe, expect, it } from "vitest"
import type { DeviceView, Installation, Room } from "@/lib/api"
import {
  commonModes,
  heaterModes,
  heaterAlone,
  heaterRooms,
  modeSpans,
  modeWhenOn,
  roomReadings,
  sharedMode,
  temperatureReader,
} from "@/lib/heaters"
import { goesWith } from "@/lib/selected-installation"

const room = (id: number, name: string, position = id): Room => ({
  id,
  name,
  position,
  created_at: 0,
  icon: null,
})

function device(
  id: number,
  kind: string,
  room_id: number | null,
  state: Record<string, unknown>,
  installation_id: number | null = null
): DeviceView {
  return {
    id,
    kind,
    traits: [`${kind}@1`],
    source: "shelly",
    source_id: 1,
    installation_id,
    reference: `ref${id}`,
    name: `Appareil ${id}`,
    room_id,
    role: null,
    measures: {} as DeviceView["measures"],
    position: 0,
    available: true,
    state,
    can_control: true,
    usage: null,
    keep_on: false,
    auto_off: null,
    favorite: false,
    apart: false,
  }
}

const relay = ["comfort", "eco", "frost", "off"]
const salon = room(1, "Salon", 2)
const chambre = room(2, "Chambre", 1)

describe("the heaters by room", () => {
  it("draws the temperature of the heater, else of a sensor of its room only", () => {
    const reads = device(1, "climate.heater", 1, { room_temp: 20 })
    const blind = device(2, "climate.heater", 1, { mode: "eco" })
    const sensor = device(3, "environment.sensor", 1, { temperature: 21 })
    const other = device(4, "environment.sensor", 2, { temperature: 18 })
    const all = [other, reads, blind, sensor]
    const of = (d: DeviceView) => {
      const r = temperatureReader(heaterAlone(d, [salon, chambre]), all)
      return r && [r.device.id, r.field]
    }
    expect(of(reads)).toEqual([1, "room_temp"])
    expect(of(blind)).toEqual([3, "temperature"])
    expect(of({ ...blind, room_id: null })).toBeNull()
  })

  it("one heater alone keeps its name and leads to its room", () => {
    const d = device(3, "climate.heater", 1, { mode: "comfort" })
    expect(heaterAlone(d, [salon, chambre])).toMatchObject({
      key: "r1",
      name: "Appareil 3",
      heaters: [d],
    })
    expect(heaterAlone({ ...d, room_id: null }, [salon]).key).toBe("d3")
  })

  it("follow the order of the rooms, a heater in no room comes last on its own", () => {
    const list = heaterRooms(
      [
        device(1, "climate.heater", 1, { mode: "comfort" }),
        device(2, "climate.heater", 2, { mode: "eco" }),
        device(3, "climate.heater", 1, { mode: "comfort" }),
        device(4, "climate.heater", null, { mode: "off" }),
        device(5, "switch.relay", 1, { on: true }),
      ],
      [salon, chambre]
    )
    expect(
      list.map((r) => [r.key, r.name, r.heaters.map((d) => d.id)])
    ).toEqual([
      ["r2", "Chambre", [2]],
      ["r1", "Salon", [1, 3]],
      ["d4", "Appareil 4", [4]],
    ])
  })

  it("offer only the modes every heater of the room takes", () => {
    const heaters = [
      device(1, "climate.heater", 1, { mode: "comfort" }),
      device(2, "climate.heater", 1, { mode: "comfort", modes: relay }),
    ]
    expect(heaterModes(heaters[0])).toHaveLength(7)
    expect(commonModes(heaters)).toEqual(relay)
  })

  it("share a mode only when they all have it", () => {
    const a = device(1, "climate.heater", 1, { mode: "comfort" })
    const b = device(2, "climate.heater", 1, { mode: "eco" })
    expect(sharedMode([a, a])).toBe("comfort")
    expect(sharedMode([a, b])).toBeNull()
  })

  it("read the room from the heaters, else from a sensor of the room", () => {
    const sensor = {
      ...device(9, "environment.sensor", 1, {
        temperature: 19.5,
        humidity: 52,
      }),
      traits: ["environment.sensor@1"],
    }
    const heaters = [
      device(1, "climate.heater", 1, { mode: "comfort", power: 800 }),
      device(2, "climate.heater", 1, { mode: "comfort", power: 400 }),
    ]
    const [r] = heaterRooms(heaters, [salon])
    expect(roomReadings(r, [...heaters, sensor])).toEqual({
      temp: 19.5,
      humidity: 52,
      power: 1200,
    })
  })

  it("show nothing of another installation", () => {
    const home = { id: 1, access: "local" } as Installation
    const office = { id: 2, access: "local" } as Installation
    const devices = [
      device(1, "climate.heater", 1, { mode: "comfort" }, 1),
      device(2, "climate.heater", 2, { mode: "eco" }, 2),
    ]
    const here = devices.filter((d) => goesWith(d, home, [home, office]))
    expect(heaterRooms(here, [salon, chambre]).map((r) => r.key)).toEqual([
      "r1",
    ])
  })
})

describe("the band of the modes", () => {
  it("places the periods, cut to the time shown, and leaves the gaps empty", () => {
    const spans = modeSpans(
      [
        { since: 0, until: 150, mode: "comfort" },
        { since: 150, until: 150, mode: "eco" },
        { since: 180, until: 400, mode: "frost" },
        { since: 180, until: 190, mode: "unknown" },
      ],
      100,
      200
    )
    expect(spans.map((s) => [s.mode, s.left, s.width])).toEqual([
      ["comfort", 0, 50],
      ["frost", 80, 20],
    ])
    expect(modeSpans([{ since: 0, until: 9, mode: "eco" }], 5, 5)).toEqual([])
  })
})

describe("modeWhenOn", () => {
  it("takes back the mode the heaters had", () => {
    expect(modeWhenOn(["comfort", "eco", "off"], "eco")).toBe("eco")
  })
  it("takes comfort when the mode is not known, or no longer taken", () => {
    expect(modeWhenOn(["comfort", "eco", "off"])).toBe("comfort")
    expect(modeWhenOn(["comfort", "eco", "off"], "frost")).toBe("comfort")
    expect(modeWhenOn(["comfort", "eco", "off"], "off")).toBe("comfort")
  })
  it("takes the warmest mode without comfort, none when there is only off", () => {
    expect(modeWhenOn(["schedule", "eco", "frost", "off"])).toBe("eco")
    expect(modeWhenOn(["off"])).toBeUndefined()
  })
})
