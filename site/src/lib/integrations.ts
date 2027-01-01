/**
 * The integrations shown on the site, read from the manifests of the modules (modules/<id>/manifest.json),
 * with the brand logos of the web interface.
 */
import type { Lang } from "./i18n"

type Names = Record<Lang, string>

interface Manifest {
  id: string
  version: string
  name: Names
  description?: Names
  models?: string[]
  internal?: boolean
  cloud?: boolean
  provides?: { traits?: string[] }
  permissions?: { network?: { lan?: boolean } }
}

export interface Integration {
  id: string
  name: Names
  models: string[]
  local: boolean
  cloud: boolean
}

export const MODULES = new Map(
  Object.values(import.meta.glob<Manifest>("../../../modules/*/manifest.json", { eager: true, import: "default" })).map((m) => [m.id, m])
)

/** The labels of what a module reads and controls. */
const TRAITS = new Map(
  Object.values(
    import.meta.glob<{ trait: string; label: Names }>("../../../server/contracts/traits/*.json", { eager: true, import: "default" })
  ).map((t) => [t.trait, t.label])
)

/** The sections in their order on the page, with their modules. A module missing here goes to "home" and is reported, to be placed. */
export const CATEGORIES = {
  bridges: ["matter", "zigbee2mqtt", "mqtt", "esphome", "bluetooth", "tasmota", "smlight", "overkiz", "energeasy_connect", "espsomfy", "rfxcom", "knx", "enocean"],
  climate: ["airzone", "daikin", "daikin_onecta", "gree", "midea", "mitsubishi_heavy", "melcloud", "melcloud_home", "panasonic", "sensibo", "nest", "dyson", "philips_air", "tado", "heatzy", "hoben", "renson", "lg_thinq", "duco", "vesync", "viessmann", "cozytouch", "vaillant", "frisquet", "ariston", "zehnder"],
  energy: ["anker", "deye", "enphase", "fronius", "hoymiles", "sunspec", "trydan", "tesla_wall_connector", "homewizard", "nut", "forecast_solar", "electricity_maps", "goodwe", "solcast", "dsmr", "goecharger", "keba", "evcc", "solaredge", "huawei_solar", "solarman", "apsystems", "marstek", "zendure", "sma", "linky_tic", "modbus_registers", "renault", "hyundai_kia", "tesla", "powerwall", "ecoflow", "ocpp", "growatt", "easee", "wallbox", "stellantis", "grdf", "victron", "sungrow", "sigenergy", "kostal", "e3dc", "solax", "opendtu", "foxess", "sonnen", "openems", "solarlog", "alphaess", "beem", "sunology", "msunpv", "f1atb"],
  prices: ["edf", "rte", "linky", "entsoe", "nordpool", "octopus", "pvpc", "weather", "met", "openweathermap", "tibber", "meteo_france"],
  lights: ["hue", "lifx", "elgato", "govee", "nanoleaf", "twinkly", "wled", "wiz", "yeelight", "magichome", "blebox", "mystrom", "lunatone", "hyperion", "tradfri", "niko", "openrgb", "artnet", "milight"],
  home: ["shelly", "tplink", "meross", "wemo", "sonoff", "tuya", "switchbot", "bond", "broadlink", "fritzbox", "xiaomi", "homekit", "tydom", "netatmo", "nuki", "rainbird", "ecowitt", "tedee", "airthings", "hydrawise", "flipr", "iopool", "intex_spa", "ikea", "klf200", "enki", "bosch_shc"],
  appliances: ["ecovacs", "roborock", "homeconnect", "miele", "roomba", "dreame", "hon", "electrolux"],
  cameras: ["reolink", "hikvision", "onvif", "unifiprotect", "frigate", "ezviz", "ring", "blink", "generic_camera", "doorbird", "dahua", "eufy"],
  life: ["agenda", "holidays", "waste", "telegram", "network_presence", "internet", "synology_dsm", "ntfy", "discord", "pushover", "free_mobile", "freebox", "livebox", "unifi", "bbox", "sfr_box", "gardena", "ondilo", "withings", "automower", "atmo_france"],
  media: ["sonos", "alexa", "soundtouch", "heos", "google_cast", "denonavr", "musiccast", "appletv", "androidtv", "firetv", "roku", "samsungtv", "webos", "dlna", "spotify", "deezer", "plex", "bluesound", "linkplay", "devialet", "onkyo", "huesyncbox", "kodi", "jellyfin", "music_assistant"],
} satisfies Record<string, string[]>
export type Category = keyof typeof CATEGORIES

/** Modules that are not integrations of their own. */
const SKIP = new Set(["ambiance", "airzone_local"])
/** The account or the cloud twin of a module, shown on the card of that module. */
const MERGE: Record<string, string> = {
  anker_cloud: "anker",
  meross_cloud: "meross",
  xiaomi_cloud: "xiaomi",
  dyson_cloud: "dyson",
  deltadore: "tydom",
}
/** Names for the site, when the one of the manifest says how it connects rather than what it is. */
const NAMES: Record<string, string> = {
  hue: "Philips Hue",
  anker: "Anker SOLIX",
  ezviz: "EZVIZ",
  govee: "Govee",
  netatmo: "Netatmo · Legrand",
  switchbot: "SwitchBot",
  hoben: "Hoben · Fondis",
  overkiz: "Somfy TaHoma",
  energeasy_connect: "Rexel Energeasy Connect",
}
/** Modules that drive the boxes of two brands: the models of the second one get a card of their own. */
const SPLIT: Record<string, { id: string; models: RegExp }> = {
  overkiz: { id: "energeasy_connect", models: /Energeasy/ },
}
/** What says too little to a visitor: the building blocks of the modules rather than a kind of device. */
const UNNAMED_TRAITS = /^(generic|remote|media\.catalog|gateway|radio|network)\b/

const same = (name: string): Names => ({ fr: name, en: name, es: name })

/** Airzone is in Breezone itself, not in a module of the library. */
export const INTEGRATIONS = new Map<string, Integration>([
  ["airzone", { id: "airzone", name: same("Airzone (WebServer, Airzone Cloud)"), models: ["Airzone WebServer", "Airzone Cloud"], local: true, cloud: true }],
])

/** Whether a module goes through an online service rather than the local network. */
const online = (m: Manifest) => m.cloud === true || m.permissions?.network?.lan !== true

for (const m of MODULES.values()) {
  if (SKIP.has(m.id) || m.internal) continue
  const id = MERGE[m.id] ?? m.id
  const card: Integration = INTEGRATIONS.get(id) ?? { id, name: same(id), models: [], local: false, cloud: false }
  if (!MERGE[m.id]) card.name = NAMES[id] ? same(NAMES[id]) : m.name
  card.models = [...new Set([...card.models, ...(m.models ?? [])])]
  card.local ||= !online(m)
  card.cloud ||= online(m)
  INTEGRATIONS.set(id, card)
}
for (const [id, other] of Object.entries(SPLIT)) {
  const card = INTEGRATIONS.get(id)
  if (!card) continue
  INTEGRATIONS.set(other.id, { ...card, id: other.id, name: same(NAMES[other.id]), models: card.models.filter((x) => other.models.test(x)) })
  card.models = card.models.filter((x) => !other.models.test(x))
}

const CATEGORY_OF = new Map(Object.entries(CATEGORIES).flatMap(([c, ids]) => ids.map((id) => [id, c as Category])))
const unplaced = [...INTEGRATIONS.keys()].filter((id) => !CATEGORY_OF.has(id))
if (unplaced.length) console.warn(`integrations: no section for ${unplaced.join(", ")} (shown in "home"; add them to CATEGORIES)`)

export const categoryOf = (id: string): Category => CATEGORY_OF.get(MERGE[id] ?? id) ?? "home"

/** The integration whose card shows a module. */
export const integrationOf = (module: string) => INTEGRATIONS.get(MERGE[module] ?? module)

export const inCategory = (category: Category, lang: Lang) =>
  [...INTEGRATIONS.values()]
    .filter((i) => categoryOf(i.id) === category)
    .sort((a, b) => a.name[lang].localeCompare(b.name[lang], lang, { sensitivity: "base" }))

export const isBeta = (module: string) => MODULES.get(module)?.version.includes("-") ?? false

export const traitLabels = (modules: string[], lang: Lang) => {
  const traits = new Set(modules.flatMap((id) => MODULES.get(id)?.provides?.traits ?? []).map((t) => t.split("@")[0]))
  return [...new Set([...traits].filter((t) => !UNNAMED_TRAITS.test(t)).flatMap((t) => TRAITS.get(t)?.[lang] ?? []))]
}
