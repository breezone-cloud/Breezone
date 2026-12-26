// Builds site/integrations.html from site/src/integrations.html: one card per integration, read from
// the manifests of the modules (modules/*/manifest.json), with the brand logos of the web interface.
// Run by site/build.sh; the page is not versioned.
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

import { brandOf } from "../../web/src/lib/brand-logos.ts"

const SITE = join(dirname(fileURLToPath(import.meta.url)), "..")
const MODULES = join(SITE, "..", "modules")

// The sections in their order on the page, with their modules. A module missing here goes to "home" and is reported, to be placed.
const CATEGORIES = {
  bridges: ["matter", "zigbee2mqtt", "mqtt", "esphome", "bluetooth", "tasmota", "smlight", "overkiz", "energeasy_connect", "espsomfy"],
  climate: ["airzone", "daikin", "daikin_onecta", "gree", "midea", "mitsubishi_heavy", "melcloud", "melcloud_home", "panasonic", "sensibo", "nest", "dyson", "philips_air", "tado", "heatzy", "hoben", "renson", "lg_thinq", "duco", "vesync"],
  energy: ["anker", "deye", "enphase", "fronius", "hoymiles", "sunspec", "trydan", "tesla_wall_connector", "homewizard", "nut", "forecast_solar", "electricity_maps", "goodwe", "solcast", "dsmr", "goecharger", "keba", "evcc", "solaredge", "huawei_solar", "solarman"],
  prices: ["edf", "rte", "linky", "entsoe", "nordpool", "octopus", "pvpc", "weather", "met", "openweathermap", "tibber", "meteo_france"],
  lights: ["hue", "lifx", "elgato", "govee", "nanoleaf", "twinkly", "wled", "wiz", "yeelight", "magichome"],
  home: ["shelly", "tplink", "meross", "wemo", "sonoff", "tuya", "switchbot", "bond", "broadlink", "fritzbox", "xiaomi", "homekit", "tydom", "netatmo", "nuki", "rainbird", "ecowitt", "tedee", "airthings", "hydrawise", "flipr", "iopool", "intex_spa"],
  appliances: ["ecovacs", "roborock", "homeconnect", "miele", "roomba", "dreame"],
  cameras: ["reolink", "hikvision", "onvif", "unifiprotect", "frigate", "ezviz", "ring", "blink", "generic_camera", "doorbird"],
  life: ["agenda", "holidays", "waste", "telegram", "network_presence", "internet", "synology_dsm", "ntfy", "discord", "pushover", "free_mobile", "freebox", "livebox", "unifi"],
  media: ["sonos", "alexa", "soundtouch", "heos", "google_cast", "denonavr", "musiccast", "appletv", "androidtv", "firetv", "roku", "samsungtv", "webos", "dlna", "spotify", "deezer", "plex", "bluesound", "linkplay", "devialet", "onkyo", "huesyncbox", "kodi", "jellyfin"],
}
// The French titles of the sections; the other languages are in the template.
const TITLES = {
  climate: "Climat et ventilation",
  energy: "Énergie solaire, batteries et recharge",
  prices: "Prix de l'électricité et météo",
  lights: "Éclairage",
  home: "Prises, volets et capteurs",
  appliances: "Électroménager et robots",
  cameras: "Caméras",
  life: "Vie de la maison",
  media: "Musique et télévision",
  bridges: "Protocoles et passerelles",
}
// Modules that are not integrations of their own.
const SKIP = new Set(["ambiance", "airzone_local"])
// The account or the cloud twin of a module, shown on the card of that module.
const MERGE = { anker_cloud: "anker", meross_cloud: "meross", xiaomi_cloud: "xiaomi", dyson_cloud: "dyson", deltadore: "tydom" }
// Names for the site, when the one of the manifest says how it connects rather than what it is.
const NAMES = {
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
// Modules that drive the boxes of two brands: the models of the second one get a card of their own.
const SPLIT = { overkiz: { id: "energeasy_connect", models: /Energeasy/ } }
// The drawing of the integrations without a brand (Lucide, ISC), as in the web interface.
const ICONS = {
  solarman: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
  huawei_solar: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
  solaredge: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
  dreame: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="8.5" r="2"/><path d="M5.5 15.5h13"/>',
  vesync: '<path d="M10.827 16.379a6.082 6.082 0 0 1-8.618-7.002l5.412 1.45a6.082 6.082 0 0 1 7.002-8.618l-1.45 5.412a6.082 6.082 0 0 1 8.618 7.002l-5.412-1.45a6.082 6.082 0 0 1-7.002 8.618l1.45-5.412Z"/><path d="M12 12v.01"/>',
  miele: '<path d="M3 6h3"/><path d="M17 6h.01"/><rect width="18" height="20" x="3" y="2" rx="2"/><circle cx="12" cy="13" r="5"/><path d="M12 18a2.5 2.5 0 0 0 0-5 2.5 2.5 0 0 1 0-5"/>',
  livebox: '<rect width="20" height="8" x="2" y="14" rx="2"/><path d="M6.01 18H6"/><path d="M10.01 18H10"/><path d="M15 10v4"/><path d="M17.84 7.17a4 4 0 0 0-5.66 0"/><path d="M20.66 4.34a8 8 0 0 0-11.31 0"/>',
  freebox: '<rect width="20" height="8" x="2" y="14" rx="2"/><path d="M6.01 18H6"/><path d="M10.01 18H10"/><path d="M15 10v4"/><path d="M17.84 7.17a4 4 0 0 0-5.66 0"/><path d="M20.66 4.34a8 8 0 0 0-11.31 0"/>',
  network_presence: '<path d="M12 20h.01"/><path d="M2 8.82a15 15 0 0 1 20 0"/><path d="M5 12.859a10 10 0 0 1 14 0"/><path d="M8.5 16.429a5 5 0 0 1 7 0"/>',
  agenda: '<path d="M8 2v4"/><path d="M16 2v4"/><rect width="18" height="18" x="3" y="4" rx="2"/><path d="M3 10h18"/><path d="M8 14h.01"/><path d="M12 14h.01"/><path d="M16 14h.01"/><path d="M8 18h.01"/><path d="M12 18h.01"/>',
  holidays: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
  waste: '<path d="M7 19H4.815a1.83 1.83 0 0 1-1.57-.881 1.79 1.79 0 0 1-.004-1.784L7.196 9.5"/><path d="M11 19h8.203a1.83 1.83 0 0 0 1.556-.89 1.78 1.78 0 0 0 0-1.775l-1.226-2.12"/><path d="m14 16-3 3 3 3"/><path d="M8.293 13.596 7.196 9.5 3.1 10.598"/><path d="m9.344 5.811 1.093-1.892A1.83 1.83 0 0 1 11.985 3a1.78 1.78 0 0 1 1.546.888l3.943 6.843"/><path d="m13.378 9.633 4.096 1.098 1.097-4.096"/>',
  internet: '<path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/>',
  generic_camera: '<path d="M16.75 12h3.632a1 1 0 0 1 .894 1.447l-2.034 4.069a1 1 0 0 1-1.708.134l-2.124-2.97"/><path d="M17.106 9.053a1 1 0 0 1 .447 1.341l-3.106 6.211a1 1 0 0 1-1.342.447L3.61 12.3a2.92 2.92 0 0 1-1.3-3.91L3.69 5.6a2.92 2.92 0 0 1 3.92-1.3z"/><path d="M2 19h3.76a2 2 0 0 0 1.8-1.1L9 15"/><path d="M2 21v-4"/><path d="M7 9h.01"/>',
  hikvision: '<path d="M16.75 12h3.632a1 1 0 0 1 .894 1.447l-2.034 4.069a1 1 0 0 1-1.708.134l-2.124-2.97"/><path d="M17.106 9.053a1 1 0 0 1 .447 1.341l-3.106 6.211a1 1 0 0 1-1.342.447L3.61 12.3a2.92 2.92 0 0 1-1.3-3.91L3.69 5.6a2.92 2.92 0 0 1 3.92-1.3z"/><path d="M2 19h3.76a2 2 0 0 0 1.8-1.1L9 15"/><path d="M2 21v-4"/><path d="M7 9h.01"/>',
  onvif: '<path d="M16.75 12h3.632a1 1 0 0 1 .894 1.447l-2.034 4.069a1 1 0 0 1-1.708.134l-2.124-2.97"/><path d="M17.106 9.053a1 1 0 0 1 .447 1.341l-3.106 6.211a1 1 0 0 1-1.342.447L3.61 12.3a2.92 2.92 0 0 1-1.3-3.91L3.69 5.6a2.92 2.92 0 0 1 3.92-1.3z"/><path d="M2 19h3.76a2 2 0 0 0 1.8-1.1L9 15"/><path d="M2 21v-4"/><path d="M7 9h.01"/>',
  blink: '<path d="m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5"/><rect x="2" y="6" width="14" height="12" rx="2"/>',
  alexa: '<rect width="16" height="20" x="4" y="2" rx="2"/><path d="M12 6h.01"/><circle cx="12" cy="14" r="4"/><path d="M12 14h.01"/>',
  ring: '<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/>',
  nuki: '<path d="M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z"/><circle cx="16.5" cy="7.5" r=".5" fill="currentColor"/>',
  bluetooth: '<path d="m7 7 10 10-5 5V2l5 5L7 17"/>',
  sensibo: '<path d="m10 20-1.25-2.5L6 18"/><path d="M10 4 8.75 6.5 6 6"/><path d="m14 20 1.25-2.5L18 18"/><path d="m14 4 1.25 2.5L18 6"/><path d="m17 21-3-6h-4"/><path d="m17 3-3 6 1.5 3"/><path d="M2 12h6.5L10 9"/><path d="m20 10-1.5 2 1.5 2"/><path d="M22 12h-6.5L14 15"/><path d="m4 10 1.5 2L4 14"/><path d="m7 21 3-6-1.5-3"/><path d="m7 3 3 6h4"/>',
  nest: '<circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="5.5"/><path d="M12 6.5V9"/>',
  rainbird: '<path d="M14 9.536V7a4 4 0 0 1 4-4h1.5a.5.5 0 0 1 .5.5V5a4 4 0 0 1-4 4 4 4 0 0 0-4 4c0 2 1 3 1 5a5 5 0 0 1-1 3"/><path d="M4 9a5 5 0 0 1 8 4 5 5 0 0 1-8-4"/><path d="M5 21h14"/>',
  espsomfy: '<path d="M3 3h18"/><path d="M20 7H8"/><path d="M20 11H8"/><path d="M10 19h10"/><path d="M8 15h12"/><path d="M4 3v14"/><circle cx="4" cy="19" r="2"/>',
  duco: '<path d="M10.827 16.379a6.082 6.082 0 0 1-8.618-7.002l5.412 1.45a6.082 6.082 0 0 1 7.002-8.618l-1.45 5.412a6.082 6.082 0 0 1 8.618 7.002l-5.412-1.45a6.082 6.082 0 0 1-7.002 8.618z"/><path d="M12 12v.01"/>',
  goodwe: '<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>',
  solcast: '<path d="M12 2v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="M20 12h2"/><path d="m19.07 4.93-1.41 1.41"/><path d="M15.947 12.65a4 4 0 0 0-5.925-4.128"/><path d="M13 22H7a5 5 0 1 1 4.9-6H13a3 3 0 0 1 0 6"/>',
  dsmr: '<path d="m12 14 4-4"/><path d="M3.34 19a10 10 0 1 1 17.32 0"/>',
  goecharger: '<path d="M6.3 20.3a2.4 2.4 0 0 0 3.4 0L12 18l-6-6-2.3 2.3a2.4 2.4 0 0 0 0 3.4Z"/><path d="m2 22 3-3"/><path d="M7.5 13.5 10 11"/><path d="M10.5 16.5 13 14"/><path d="m18 3-4 4h6l-4 4"/>',
  keba: '<path d="M6.3 20.3a2.4 2.4 0 0 0 3.4 0L12 18l-6-6-2.3 2.3a2.4 2.4 0 0 0 0 3.4Z"/><path d="m2 22 3-3"/><path d="M7.5 13.5 10 11"/><path d="M10.5 16.5 13 14"/><path d="m18 3-4 4h6l-4 4"/>',
  evcc: '<path d="M6.3 20.3a2.4 2.4 0 0 0 3.4 0L12 18l-6-6-2.3 2.3a2.4 2.4 0 0 0 0 3.4Z"/><path d="m2 22 3-3"/><path d="M7.5 13.5 10 11"/><path d="M10.5 16.5 13 14"/><path d="m18 3-4 4h6l-4 4"/>',
  tibber: '<path d="M15.914 4a1.5 1.5 0 0 0-2.474-1.561l-9 9A1.5 1.5 0 0 0 5.5 14h4.002a.5.5 0 0 1 .471.666L8.086 20a1.5 1.5 0 0 0 2.475 1.56l9-9A1.5 1.5 0 0 0 18.5 10h-3.997a.5.5 0 0 1-.472-.667z"/>',
  meteo_france: '<path d="M4 14.899A7 7 0 1 1 15.71 8h1.79a4.5 4.5 0 0 1 2.5 8.242"/><path d="M16 14v6"/><path d="M8 14v6"/><path d="M12 16v6"/>',
  tedee: '<path d="M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z"/><circle cx="16.5" cy="7.5" r=".5" fill="currentColor"/>',
  airthings: '<path d="M12.8 19.6A2 2 0 1 0 14 16H2"/><path d="M17.5 8a2.5 2.5 0 1 1 2 4H2"/><path d="M9.8 4.4A2 2 0 1 1 11 8H2"/>',
  hydrawise: '<path d="M14 9.536V7a4 4 0 0 1 4-4h1.5a.5.5 0 0 1 .5.5V5a4 4 0 0 1-4 4 4 4 0 0 0-4 4c0 2 1 3 1 5a5 5 0 0 1-1 3"/><path d="M4 9a5 5 0 0 1 8 4 5 5 0 0 1-8-4"/><path d="M5 21h14"/>',
  flipr: '<path d="M2 12q2.5 2 5 0t5 0 5 0 5 0"/><path d="M2 19q2.5 2 5 0t5 0 5 0 5 0"/><path d="M2 5q2.5 2 5 0t5 0 5 0 5 0"/>',
  iopool: '<path d="M2 12q2.5 2 5 0t5 0 5 0 5 0"/><path d="M2 19q2.5 2 5 0t5 0 5 0 5 0"/><path d="M2 5q2.5 2 5 0t5 0 5 0 5 0"/>',
  intex_spa: '<path d="M10 4 8 6"/><path d="M17 19v2"/><path d="M2 12h20"/><path d="M7 19v2"/><path d="M9 5 7.621 3.621A2.121 2.121 0 0 0 4 5v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-5"/>',
  doorbird: '<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/>',
  pushover: '<path d="M10.268 21a2 2 0 0 0 3.464 0"/><path d="M22 8c0-2.3-.8-4.3-2-6"/><path d="M3.262 15.326A1 1 0 0 0 4 17h16a1 1 0 0 0 .74-1.673C19.41 13.956 18 12.499 18 8A6 6 0 0 0 6 8c0 4.499-1.411 5.956-2.738 7.326"/><path d="M4 2C2.8 3.7 2 5.7 2 8"/>',
  free_mobile: '<path d="M22 17a2 2 0 0 1-2 2H6.828a2 2 0 0 0-1.414.586l-2.202 2.202A.71.71 0 0 1 2 21.286V5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2z"/>',
  linkplay: '<rect width="16" height="20" x="4" y="2" rx="2"/><path d="M12 6h.01"/><circle cx="12" cy="14" r="4"/><path d="M12 14h.01"/>',
  devialet: '<rect width="16" height="20" x="4" y="2" rx="2"/><path d="M12 6h.01"/><circle cx="12" cy="14" r="4"/><path d="M12 14h.01"/>',
  onkyo: '<rect width="16" height="20" x="4" y="2" rx="2"/><path d="M12 6h.01"/><circle cx="12" cy="14" r="4"/><path d="M12 14h.01"/>',
}
// Airzone is in Breezone itself, not in a module.
const BUILT_IN = [
  {
    id: "airzone",
    name: { fr: "Airzone (WebServer, Airzone Cloud)", en: "Airzone (WebServer, Airzone Cloud)", es: "Airzone (WebServer, Airzone Cloud)" },
    models: ["Airzone WebServer", "Airzone Cloud"],
    local: true,
    cloud: true,
  },
]

const escape = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c])

function pale(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.4
}

const integrations = new Map(BUILT_IN.map((i) => [i.id, i]))
for (const dir of readdirSync(MODULES)) {
  const file = join(MODULES, dir, "manifest.json")
  if (!existsSync(file)) continue
  const m = JSON.parse(readFileSync(file, "utf8"))
  if (SKIP.has(m.id) || m.internal) continue
  const id = MERGE[m.id] ?? m.id
  const net = m.permissions?.network ?? {}
  const cloud = m.cloud === true || net.lan !== true
  const card = integrations.get(id) ?? { id, name: {}, models: [], local: false, cloud: false }
  if (!MERGE[m.id]) card.name = NAMES[id] ? { fr: NAMES[id], en: NAMES[id], es: NAMES[id] } : m.name
  card.models.push(...(m.models ?? []).filter((x) => !card.models.includes(x)))
  card.local ||= !cloud
  card.cloud ||= cloud
  integrations.set(id, card)
  const other = SPLIT[id]
  if (other) {
    const name = NAMES[other.id]
    const models = card.models.filter((x) => other.models.test(x))
    card.models = card.models.filter((x) => !other.models.test(x))
    integrations.set(other.id, { ...card, id: other.id, name: { fr: name, en: name, es: name }, models })
  }
}

const categoryOf = new Map(Object.entries(CATEGORIES).flatMap(([c, ids]) => ids.map((id) => [id, c])))
const unplaced = [...integrations.keys()].filter((id) => !categoryOf.has(id))
const unbranded = [...integrations.keys()].filter((id) => !brandOf(id) && !ICONS[id])
if (unbranded.length) console.warn(`integrations: no logo for ${unbranded.join(", ")} (shown by an initial; add them to web/src/lib/brand-logos.ts)`)
if (unplaced.length) console.warn(`integrations: no section for ${unplaced.join(", ")} (shown in "home"; add them to CATEGORIES)`)

function logo(id, name) {
  const brand = brandOf(id)
  if (!brand) {
    const icon = ICONS[id]
    const inside = icon
      ? `<svg viewBox="0 0 24 24" class="size-6" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${icon}</svg>`
      : escape(name[0].toUpperCase())
    return `<span class="grid size-12 shrink-0 place-items-center rounded-xl bg-white/5 text-sm font-semibold text-primary ring-1 ring-white/10 ring-inset" aria-hidden="true">${inside}</span>`
  }
  const ink = pale(brand.color) ? "#141414" : "#ffffff"
  return `<span class="grid size-12 shrink-0 place-items-center rounded-xl ring-1 ring-white/10 ring-inset" style="background:${brand.color}" aria-hidden="true"><svg viewBox="0 0 24 24" class="size-6" fill="${ink}"><path d="${brand.path}"/></svg></span>`
}

function card(i, category) {
  const fr = i.name.fr
  const others = ["en", "es"].filter((l) => i.name[l] && i.name[l] !== fr).map((l) => ` data-name-${l}="${escape(i.name[l])}"`).join("")
  const shown = i.models.slice(0, 4).join(", ") + (i.models.length > 4 ? ` +${i.models.length - 4}` : "")
  const search = [fr, i.name.en, i.name.es, ...i.models].join(" ").toLowerCase()
  const tags = [
    i.local && `<span class="rounded-full border border-primary/40 px-2 py-0.5 text-xs text-primary" data-i18n="tag_local">local</span>`,
    i.cloud && `<span class="rounded-full border border-white/15 px-2 py-0.5 text-xs text-white/50" data-i18n="tag_cloud">cloud</span>`,
  ].filter(Boolean)
  return `<article class="integration flex gap-4 rounded-2xl border border-white/5 bg-darkmode p-5 transition-colors hover:border-primary/40" data-cat="${category}" data-search="${escape(search)}">
  ${logo(i.id, fr)}
  <div class="min-w-0 flex-1">
    <h3 class="font-medium text-white/90"${others}>${escape(fr)}</h3>
    ${shown ? `<p class="mt-1 line-clamp-2 text-xs leading-5 text-white/50" title="${escape(i.models.join(", "))}">${escape(shown)}</p>` : ""}
    <div class="mt-2 flex flex-wrap gap-1.5">${tags.join("")}</div>
  </div>
</article>`
}

const byName = (a, b) => a.name.fr.localeCompare(b.name.fr, "fr", { sensitivity: "base" })
const sections = Object.keys(CATEGORIES)
  .map((category) => {
    const cards = [...integrations.values()].filter((i) => (categoryOf.get(i.id) ?? "home") === category).sort(byName)
    if (!cards.length) return ""
    return `<section class="category scroll-mt-28 py-0! pb-14!" id="${category}" data-cat="${category}">
  <h2 class="mb-6 text-2xl! sm:text-3xl!" data-i18n="c_${category}">${escape(TITLES[category])}</h2>
  <div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
${cards.map((i) => card(i, category)).join("\n")}
  </div>
</section>`
  })
  .join("\n")

const template = readFileSync(join(SITE, "src", "integrations.html"), "utf8")
const page = template.replace("<!-- SECTIONS -->", sections).replaceAll("<!-- COUNT -->", String(integrations.size))
writeFileSync(join(SITE, "integrations.html"), page)
console.log(`integrations: ${integrations.size} integrations in site/integrations.html`)
