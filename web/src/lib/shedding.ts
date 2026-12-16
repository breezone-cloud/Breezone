import { useQuery } from "@tanstack/react-query"
import {
  api,
  type DeviceView,
  type Room,
  type ShedAction,
  type ShedDevice,
  type ShedHold,
} from "@/lib/api"
import { heaterMode, isMode, type HeaterMode } from "@/lib/heaters"

/** A line of load shedding: the heaters of a room together, a relay on its own. */
export type ShedLine = {
  key: string
  name: string
  room_id: number | null
  kind: "heater" | "relay"
  devices: ShedDevice[]
  action: ShedAction
  state: ShedDevice["state"]
  /** What its devices draw (W), when they say. */
  power: number | null
}

const STATE_ORDER: ShedDevice["state"][] = [
  "shed",
  "window",
  "ready",
  "idle",
  "offline",
]

/** The list of load shedding as lines, in its order: a room comes where its first heater is. */
export function shedLines(devices: ShedDevice[], rooms: Room[]): ShedLine[] {
  const lines: ShedLine[] = []
  for (const d of devices) {
    const room =
      d.kind === "heater" && d.room_id !== null
        ? rooms.find((r) => r.id === d.room_id)
        : undefined
    const key = room ? `r${room.id}` : `d${d.device_id}`
    const line = lines.find((l) => l.key === key)
    if (line) line.devices.push(d)
    else
      lines.push({
        key,
        name: room?.name ?? d.name,
        room_id: room?.id ?? null,
        kind: d.kind,
        devices: [d],
        action: d.action ?? (d.kind === "relay" ? "off" : "eco"),
        state: d.state,
        power: null,
      })
  }
  for (const l of lines) {
    l.state =
      STATE_ORDER.find((s) => l.devices.some((d) => d.state === s)) ?? "idle"
    if (l.devices.some((d) => d.state !== "offline") && l.state === "offline")
      l.state = "idle"
    const powers = l.devices
      .map((d) => d.power)
      .filter((p): p is number => p !== null)
    l.power = powers.length ? powers.reduce((a, b) => a + b, 0) : null
  }
  return lines
}

/** The list sent back: each device of a line with the action of its line. */
export function lineEntries(lines: ShedLine[]) {
  return lines.flatMap((l) =>
    l.devices.map((d) => ({
      device_id: d.device_id,
      action: l.kind === "relay" ? ("off" as const) : l.action,
    }))
  )
}

/** Why the heaters of a room are held (an open window first), and the mode chosen for them. */
export function roomHold(
  heaters: DeviceView[],
  holds: ShedHold[]
): { reason: "shed" | "window"; chosen: HeaterMode | null } | null {
  const held = holds.filter((h) => heaters.some((d) => d.id === h.device_id))
  if (held.length === 0) return null
  const chosen = new Set(
    heaters.map((d) => {
      const c = held.find((h) => h.device_id === d.id)?.chosen
      return c !== undefined ? (isMode(c) ? c : null) : heaterMode(d)
    })
  )
  return {
    reason: held.some((h) => h.reason === "window") ? "window" : "shed",
    chosen: chosen.size === 1 ? [...chosen][0] : null,
  }
}

export function useShedding() {
  return useQuery({
    queryKey: ["shedding"],
    queryFn: api.shedding,
    refetchInterval: 10_000,
  })
}

/** The devices held now (load shedding or an open window). */
export function useHolds(): ShedHold[] {
  return useShedding().data?.holds ?? []
}
