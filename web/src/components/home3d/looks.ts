import type { DeviceView } from "@/lib/api"
import { chargerStatus } from "@/lib/charger"
import { coverView, isCover } from "@/lib/covers"
import { deviceType, hasTrait } from "@/lib/device-icons"
import { heaterMode, isHeater } from "@/lib/heaters"
import { linkedItems, type HomePlan, type PlacedDevice } from "@/lib/home-plan"
import { t } from "@/lib/i18n"
import { glow } from "@/lib/light-color"
import { isLampPlug } from "@/lib/plug-usage"

export type LookId =
  | "ceiling"
  | "pendant"
  | "floor_lamp"
  | "table_lamp"
  | "strip"
  | "wall_lamp"
  | "garden_lamp"
  | "ac"
  | "ac_vent"
  | "ac_ceiling"
  | "radiator"
  | "towel_rail"
  | "stove"
  | "stove_insert"
  | "thermostat"
  | "shutter"
  | "tv"
  | "speaker"
  | "robot"
  | "camera"
  | "charger"
  | "leak"
  | "smoke"
  | "sensor"
  | "plug"
  | "vent"
  | "cabinet"
  | "sprinkler"

type Family = "light" | "climate" | "cover" | "other"

/** Under the ceiling of its floor. */
export const TOP = "top"

/** What a device may look like, and the height it is given first. */
export const LOOKS: {
  id: LookId
  label: string
  family: Family
  h: number | typeof TOP
}[] = [
  { id: "ceiling", label: t("Plafonnier"), family: "light", h: TOP },
  { id: "pendant", label: t("Suspension"), family: "light", h: 1.75 },
  { id: "floor_lamp", label: t("Lampadaire"), family: "light", h: 0 },
  { id: "table_lamp", label: t("Lampe à poser"), family: "light", h: 0.5 },
  { id: "strip", label: t("Ruban"), family: "light", h: 0.45 },
  { id: "wall_lamp", label: t("Applique"), family: "light", h: 1.9 },
  { id: "garden_lamp", label: t("Borne de jardin"), family: "light", h: 0 },
  { id: "ac", label: t("Unité murale"), family: "climate", h: 2.15 },
  {
    id: "ac_vent",
    label: t("Bouche de climatisation, au mur"),
    family: "climate",
    h: 2.15,
  },
  {
    id: "ac_ceiling",
    label: t("Bouche de climatisation, au plafond"),
    family: "climate",
    h: TOP,
  },
  { id: "radiator", label: t("Radiateur"), family: "climate", h: 0.12 },
  {
    id: "towel_rail",
    label: t("Sèche-serviettes"),
    family: "climate",
    h: 0.3,
  },
  { id: "stove", label: t("Poêle à granulés"), family: "climate", h: 0 },
  {
    id: "stove_insert",
    label: t("Poêle encastrable, conduit au plafond"),
    family: "climate",
    h: 0.41,
  },
  { id: "thermostat", label: t("Thermostat"), family: "climate", h: 1.1 },
  { id: "shutter", label: t("Volet"), family: "cover", h: 0 },
  { id: "tv", label: t("Téléviseur"), family: "other", h: 1.05 },
  { id: "speaker", label: t("Enceinte"), family: "other", h: 0.5 },
  { id: "robot", label: t("Robot"), family: "other", h: 0 },
  { id: "camera", label: t("Caméra"), family: "other", h: 2.3 },
  { id: "charger", label: t("Borne de recharge"), family: "other", h: 1.1 },
  { id: "leak", label: t("Détecteur de fuite"), family: "other", h: 0 },
  { id: "smoke", label: t("Détecteur de fumée"), family: "other", h: TOP },
  { id: "sensor", label: t("Capteur"), family: "other", h: 1.6 },
  { id: "plug", label: t("Prise"), family: "other", h: 0.3 },
  { id: "vent", label: t("Bouche de ventilation"), family: "other", h: TOP },
  { id: "cabinet", label: t("Coffret"), family: "other", h: 1.2 },
  { id: "sprinkler", label: t("Arroseur"), family: "other", h: 0 },
]

export const LOOK = new Map(LOOKS.map((l) => [l.id as string, l]))

const isLight = (d: DeviceView) => hasTrait(d, "light") || isLampPlug(d)

function familyOf(d: DeviceView): Family {
  if (isCover(d)) return "cover"
  if (isLight(d)) return "light"
  return deviceType(d).id === "climate" ? "climate" : "other"
}

/** What a device looks like when nobody chose it. */
export function guessLook(d: DeviceView): LookId {
  if (isCover(d)) return "shutter"
  if (hasTrait(d, "light")) return "ceiling"
  if (isLampPlug(d)) return "table_lamp"
  if (hasTrait(d, "vacuum")) return "robot"
  if (hasTrait(d, "sensor.leak")) return "leak"
  if (hasTrait(d, "sensor.smoke")) return "smoke"
  switch (deviceType(d).id) {
    case "climate":
      if (isHeater(d)) return "radiator"
      return d.source === "hoben" ? "stove" : "ac"
    case "tv":
      return "tv"
    case "speaker":
      return "speaker"
    case "camera":
      return "camera"
    case "charger":
      return "charger"
    case "ventilation":
    case "room-air":
      return "vent"
    case "solar":
    case "battery":
    case "energy":
      return "cabinet"
    case "sensor":
      return "sensor"
    default:
      return "plug"
  }
}

/** The looks offered for a device: those of its family first said, the others for what has none. */
export function looksFor(d: DeviceView) {
  const family = familyOf(d)
  // A plug may feed a lamp nobody told about.
  if (family === "other" && hasTrait(d, "switch.relay"))
    return LOOKS.filter((l) => l.family !== "cover")
  return LOOKS.filter((l) => l.family === family)
}

/** The height a look is given first, on a floor this high. */
export function firstHeight(look: string, ceiling: number) {
  const h = LOOK.get(look)?.h ?? 1
  return h === TOP ? Math.max(0, ceiling - 0.04) : h
}

export type Aim = {
  id: string
  label: string
  /** Where to, in the frame of the device: to the right, up, to the front. None: all around. */
  ways: [number, number, number][]
}

const AIR_AIMS: Aim[] = [
  { id: "front", label: t("Devant"), ways: [[0, -0.4, 1]] },
  { id: "down", label: t("Bas"), ways: [[0, -1, 0]] },
  { id: "left", label: t("Gauche"), ways: [[-0.7, -0.4, 0.7]] },
  { id: "right", label: t("Droite"), ways: [[0.7, -0.4, 0.7]] },
]
const CEILING_AIMS: Aim[] = [
  {
    id: "sides",
    label: t("Deux côtés"),
    ways: [
      [0, -1, 0.7],
      [0, -1, -0.7],
    ],
  },
  { id: "front", label: t("Un côté"), ways: [[0, -1, 0.7]] },
  { id: "down", label: t("Bas"), ways: [[0, -1, 0]] },
]
const LIGHT_AIMS: Aim[] = [
  { id: "all", label: t("Partout"), ways: [] },
  { id: "down", label: t("Bas"), ways: [[0, -1, 0]] },
  { id: "up", label: t("Haut"), ways: [[0, 1, 0]] },
  { id: "front", label: t("Devant"), ways: [[0, 0, 1]] },
]

/** Where the light of a lamp of the furniture may go: nothing tells which side is its front. */
export const itemAims = LIGHT_AIMS.filter((a) => a.id !== "front")

/** Where the air or the light of a look may go, the usual one first; none: it gives neither. */
export function aimsOf(look: string): Aim[] {
  if (look === "ac_ceiling") return CEILING_AIMS
  if (look === "ac" || look === "ac_vent") return AIR_AIMS
  return LOOK.get(look)?.family === "light" ? LIGHT_AIMS : []
}

export const aimOf = (look: string, aim?: string): Aim | undefined => {
  const all = aimsOf(look)
  return all.find((a) => a.id === aim) ?? all[0]
}

/** What a device shows in the home, now. */
export type LiveLook = {
  id: number
  look: LookId
  family: Family
  on: boolean
  /** Lights: 0 to 100. */
  bright: number
  color: string
  mode: "cool" | "heat"
  /** Openings: 0 closed, 100 open. */
  position: number
  alert: boolean
  /** Chargers: what they do for the car. */
  charge?: string
}

/** What a car shows of its charger; nothing while it is not plugged in. */
export const CHARGE: Record<string, string> = {
  charging: "#5be08a",
  plugged: "#ffb84d",
  paused: "#9d8cff",
  fault: "#ff4d4d",
}

const COOL = "#6cc4ff"
const HEAT = "#ff9a55"
export const TONE = { cool: COOL, heat: HEAT }

/** What the devices of the plan show now, placed or shown by a piece of furniture. */
export const liveLooks = (plan: HomePlan, devices: DeviceView[]) =>
  // One that is both keeps the look it was given.
  [...linkedItems(plan), ...plan.devices].flatMap((p) => {
    const d = devices.find((x) => x.id === p.device_id)
    return d ? [[d.id, liveLook(d, "item" in p ? {} : p)] as const] : []
  })

export function liveLook(
  d: DeviceView,
  placed: Pick<PlacedDevice, "look"> = {}
): LiveLook {
  const s = (d.state ?? {}) as Record<string, unknown>
  const family = familyOf(d)
  const known = placed.look && LOOK.has(placed.look)
  const charge =
    d.available && hasTrait(d, "ev.charger")
      ? chargerStatus(s as Parameters<typeof chargerStatus>[0])
      : undefined
  const live: LiveLook = {
    id: d.id,
    look: known ? (placed.look as LookId) : guessLook(d),
    family,
    on: s.on === true,
    bright: 100,
    color: "#ffd59a",
    mode: "heat",
    position: 100,
    alert: s.leak === true || s.smoke === true,
    ...(charge && { charge }),
  }
  if (!d.available) return { ...live, on: false, alert: false }
  if (s.reachable === false) live.on = false
  if (family === "light") {
    if (typeof s.brightness === "number")
      live.bright = Math.max(5, s.brightness)
    live.color = glow(s)
  } else if (family === "cover") {
    live.position = coverView(d).position ?? 100
    live.on = live.position > 0
  } else if (family === "climate") {
    if (isHeater(d)) live.on = !["off", null].includes(heaterMode(d))
    if (s.mode === "cooling" || s.mode === "dry") live.mode = "cool"
  } else if (typeof s.on !== "boolean") {
    live.on =
      live.alert ||
      s.playing === true ||
      s.motion === true ||
      s.presence === true ||
      s.open === true ||
      s.status === "cleaning" ||
      s.boost === true ||
      charge === "charging"
  }
  return live
}

export { isLight }
