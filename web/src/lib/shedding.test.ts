import { describe, expect, it } from "vitest"
import type { DeviceView, Room, ShedDevice, ShedHold } from "@/lib/api"
import { lineEntries, roomHold, shedLines } from "@/lib/shedding"

const room = (id: number, name: string): Room => ({
  id,
  name,
  position: id,
  created_at: 0,
  icon: null,
})

const shed = (
  device_id: number,
  room_id: number | null,
  kind: ShedDevice["kind"] = "heater",
  state: ShedDevice["state"] = "ready",
  power: number | null = null
): ShedDevice => ({
  device_id,
  name: `D${device_id}`,
  room_id,
  kind,
  action: kind === "relay" ? "off" : "eco",
  state,
  power,
})

const heater = (id: number, mode: string): DeviceView =>
  ({ id, kind: "climate.heater", state: { mode } }) as unknown as DeviceView

const hold = (
  device_id: number,
  reason: ShedHold["reason"],
  chosen: string
): ShedHold => ({ device_id, reason, chosen, since: 0 })

const rooms = [room(1, "Bureau"), room(2, "Chambre")]

describe("the lines of load shedding", () => {
  it("put the heaters of a room together, where its first one is", () => {
    const lines = shedLines(
      [
        shed(10, 1, "heater", "shed", 1500),
        shed(20, 2),
        shed(30, null, "relay", "idle"),
        shed(11, 1, "heater", "ready", 300),
      ],
      rooms
    )
    expect(lines.map((l) => l.name)).toEqual(["Bureau", "Chambre", "D30"])
    expect(lines[0].devices.map((d) => d.device_id)).toEqual([10, 11])
    expect(lines[0].state).toBe("shed")
    expect(lines[0].power).toBe(1800)
    expect(lines[2].kind).toBe("relay")
  })

  it("send each device back with the action of its line, a relay off", () => {
    const lines = shedLines(
      [shed(10, 1), shed(11, 1), shed(30, null, "relay")],
      rooms
    )
    lines[0].action = "frost"
    expect(lineEntries(lines)).toEqual([
      { device_id: 10, action: "frost" },
      { device_id: 11, action: "frost" },
      { device_id: 30, action: "off" },
    ])
  })

  it("show nothing of a room of another installation", () => {
    // A heater whose room is not one of this server's: on its own, under its own name.
    const lines = shedLines([shed(40, 99)], rooms)
    expect(lines.map((l) => [l.key, l.name])).toEqual([["d40", "D40"]])
  })
})

describe("the hold of a room", () => {
  const heaters = [heater(1, "eco"), heater(2, "eco")]

  it("is none when no heater of the room is held", () => {
    expect(roomHold(heaters, [hold(9, "shed", "comfort")])).toBeNull()
  })

  it("gives the mode chosen, kept for later", () => {
    expect(
      roomHold(heaters, [
        hold(1, "shed", "comfort"),
        hold(2, "shed", "comfort"),
      ])
    ).toEqual({ reason: "shed", chosen: "comfort" })
  })

  it("puts an open window first, and no mode when they differ", () => {
    expect(
      roomHold(heaters, [
        hold(1, "window", "comfort"),
        hold(2, "shed", "schedule"),
      ])
    ).toEqual({ reason: "window", chosen: null })
  })
})
