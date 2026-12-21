// Builds site/integrations.html from site/src/integrations.html: one card per integration, read from
// the manifests of the modules (modules/*/manifest.json), with the brand logos of the web interface.
// Run by site/build.sh; the page is not versioned.
import { readdirSync, readFileSync, writeFileSync, existsSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"

import { brandOf } from "../../web/src/lib/brand-logos.ts"

const SITE = join(dirname(fileURLToPath(import.meta.url)), "..")
const MODULES = join(SITE, "..", "modules")

// The section of each module. A module missing here goes to "home" and is reported, to be placed.
const CATEGORIES = {
  climate: ["airzone", "daikin", "gree", "heatzy", "hoben", "renson", "lg_thinq"],
  energy: ["anker", "deye", "enphase", "fronius", "hoymiles", "sunspec", "trydan", "tesla_wall_connector", "homewizard", "nut", "forecast_solar", "electricity_maps"],
  prices: ["edf", "rte", "linky", "entsoe", "nordpool", "octopus", "pvpc", "weather", "met", "openweathermap"],
  lights: ["hue", "lifx", "elgato", "govee", "nanoleaf", "twinkly", "wled", "wiz", "yeelight", "magichome"],
  home: ["shelly", "tplink", "meross", "wemo", "sonoff", "tuya", "switchbot", "bond", "broadlink", "fritzbox", "xiaomi", "homekit", "overkiz", "tydom", "netatmo", "ecowitt"],
  appliances: ["ecovacs", "roborock", "homeconnect"],
  cameras: ["reolink", "unifiprotect", "ezviz", "generic_camera"],
  media: ["sonos", "heos", "denonavr", "musiccast", "appletv", "androidtv", "roku", "samsungtv", "webos", "spotify", "deezer", "plex"],
  bridges: ["matter", "zigbee2mqtt", "mqtt", "esphome", "tasmota", "smlight"],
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
  media: "Musique et télévision",
  bridges: "Protocoles et passerelles",
}
// Modules that are not integrations of their own.
const SKIP = new Set(["ambiance", "airzone_local"])
// The account or the cloud twin of a module, shown on the card of that module.
const MERGE = { anker_cloud: "anker", meross_cloud: "meross", xiaomi_cloud: "xiaomi", deltadore: "tydom" }
// Names for the site, when the one of the manifest says how it connects rather than what it is.
const NAMES = {
  hue: "Philips Hue",
  anker: "Anker SOLIX",
  ezviz: "EZVIZ",
  govee: "Govee",
  netatmo: "Netatmo · Legrand",
  switchbot: "SwitchBot",
  hoben: "Hoben · Fondis",
}
// The colour of brands without a logo yet, behind their initial (approximate: to replace by the
// colour of the logo when it comes, in web/src/lib/brand-logos.ts).
const COLORS = {
  edf: "#FE5815",
  fronius: "#E2001A",
  nanoleaf: "#3EAF29",
  octopus: "#F050F8",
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
}

const categoryOf = new Map(Object.entries(CATEGORIES).flatMap(([c, ids]) => ids.map((id) => [id, c])))
const unplaced = [...integrations.keys()].filter((id) => !categoryOf.has(id))
if (unplaced.length) console.warn(`integrations: no section for ${unplaced.join(", ")} (shown in "home"; add them to CATEGORIES)`)

function logo(id, name) {
  const brand = brandOf(id)
  if (!brand) {
    const initials = id === "edf" ? "E" : name.replace(/\(.*?\)/g, "").trim()[0].toUpperCase()
    const color = COLORS[id]
    if (color) {
      const ink = pale(color) ? "#141414" : "#ffffff"
      return `<span class="grid size-12 shrink-0 place-items-center rounded-xl text-lg font-bold ring-1 ring-white/10 ring-inset" style="background:${color};color:${ink}" aria-hidden="true">${escape(initials)}</span>`
    }
    return `<span class="grid size-12 shrink-0 place-items-center rounded-xl bg-white/5 text-sm font-semibold text-primary ring-1 ring-white/10 ring-inset" aria-hidden="true">${escape(initials)}</span>`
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
  return `<article class="integration flex gap-4 rounded-2xl bg-darkmode p-5 ring-1 ring-white/5 transition hover:ring-primary/40" data-cat="${category}" data-local="${i.local ? 1 : 0}" data-search="${escape(search)}">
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
