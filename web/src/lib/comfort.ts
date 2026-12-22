import type {
  ComfortEffect,
  ComfortLevel,
  ComfortProfileInput,
  ComfortRoom,
  ComfortSettings,
  DeviceView,
  Installation,
} from "@/lib/api"
import { t } from "@/lib/i18n"
import { ofThisServer } from "@/lib/selected-installation"

/** The colours a comfort profile may take: orange, purple and blue first, those of the modes. */
export const COMFORT_COLORS = [
  "#f97316",
  "#a78bfa",
  "#38bdf8",
  "#22c55e",
  "#f59e0b",
  "#ef4444",
]

export const MAX_COMFORT_PROFILES = 20

export const isZone = (d: Pick<DeviceView, "traits">) =>
  d.traits.some((x) => x.startsWith("climate.zone@"))
export const isPilotHeater = (d: Pick<DeviceView, "traits">) =>
  d.traits.some((x) => x.startsWith("climate.heater@"))

/** The devices of this home a comfort profile may set, in a room or anywhere. */
export function comfortDevices(
  devices: DeviceView[],
  all: Installation[],
  room_id: number | null = null
) {
  return devices.filter(
    (d) =>
      ofThisServer(d, all) &&
      (room_id === null || d.room_id === room_id) &&
      (isZone(d) || isPilotHeater(d))
  )
}

/** The columns of a profile worth showing in this home. */
export function comfortColumns(devices: DeviceView[], all: Installation[]) {
  const zones = devices.filter(isZone)
  const cools = zones.some((d) => {
    const inst = all.find((i) => i.id === d.installation_id)
    if (inst)
      return inst.zones.some((z) =>
        z.modes.some((m) => m === "cooling" || m === "auto")
      )
    const s = d.state ?? {}
    const modes = Array.isArray(s.modes) ? s.modes : []
    return (
      s.mode === "cooling" ||
      s.mode === "auto" ||
      s.cool_setpoint != null ||
      modes.includes("cooling")
    )
  })
  return {
    zones: zones.length > 0,
    cools,
    heaters: devices.some(isPilotHeater),
  }
}
export type ComfortColumns = ReturnType<typeof comfortColumns>

/** The profiles proposed to a home that has none. */
export function suggestedProfiles(c: ComfortColumns): ComfortProfileInput[] {
  const one = (
    name: string,
    color: string,
    heat: ComfortLevel,
    cool: ComfortLevel,
    heater: string
  ): ComfortProfileInput => ({
    name,
    color,
    mode: null,
    heat: c.zones ? heat : null,
    cool: c.cools ? cool : null,
    heater: c.heaters ? heater : null,
    rooms: [],
  })
  return [
    one(t("Confort"), COMFORT_COLORS[0], 20, 25, "comfort"),
    one(t("Éco"), COMFORT_COLORS[1], 17, 27, "eco"),
    one(t("Absent"), COMFORT_COLORS[2], 12, "off", "frost"),
  ]
}

const roomSets = (r: ComfortRoom) =>
  r.heat != null || r.cool != null || r.heater != null

/** The profile sets something (the server refuses one that does not). */
export function setsSomething(s: ComfortSettings) {
  return (
    s.mode !== null ||
    s.heat !== null ||
    s.cool !== null ||
    s.heater !== null ||
    s.rooms.some(roomSets)
  )
}

/** Which of the profiles is meant by a word ("Éco"), else the one at `index`. */
export function profileLike<P extends { name: string }>(
  profiles: P[],
  word: RegExp,
  index: number
): P | undefined {
  return (
    profiles.find((p) => word.test(p.name)) ??
    profiles[Math.min(index, profiles.length - 1)]
  )
}
export const COMFORT_WORD = /conf|comf/i
export const ECO_WORD = /[ée]co|night|nuit|noche/i
export const AWAY_WORD = /absen|ausen|away|vacan|holiday/i

/** The colour of a stretch of a frieze: its profile's, or that of what is set. */
export function comfortColor(
  e: ComfortEffect | null,
  profiles: { id: number; color: string | null }[]
) {
  if (!e) return "transparent"
  if (e.mode === "comfort")
    return (
      profiles.find((p) => p.id === e.profile_id)?.color ?? "var(--primary)"
    )
  if (e.on === false || e.to === "off" || e.to === "stop") return "var(--muted)"
  switch (e.to) {
    case "cooling":
    case "frost":
      return "var(--cool)"
    case "heating":
    case "aux_heating":
    case "comfort":
    case "comfort_1":
    case "comfort_2":
      return "var(--heat)"
    case "eco":
    case "fan":
      return "var(--fan)"
    default:
      return "var(--primary)"
  }
}

/** Nothing is asked for: the stretch is written in grey. */
export const isQuiet = (e: ComfortEffect | null) =>
  !e || comfortColor(e, []) === "var(--muted)"

/** Days that follow each other ("lun. – ven."), or their list; `names`: Monday first. */
export function daysRange(days: number[], names: string[]) {
  if (days.length === 7) return t("Tous les jours")
  const sorted = [...days].sort((a, b) => a - b)
  const name = (d: number) => {
    const n = names[d - 1]
    return n.charAt(0).toUpperCase() + n.slice(1)
  }
  const follow = sorted.every((d, i) => i === 0 || d === sorted[i - 1] + 1)
  return follow && sorted.length > 1
    ? `${name(sorted[0])} – ${name(sorted[sorted.length - 1])}`
    : sorted.map(name).join(", ")
}
