import type {
  AccountView,
  LibraryModule,
  ModuleManifest,
  ModuleView,
  SourceView,
} from "@/lib/api"
import { lang, t } from "@/lib/i18n"

/** The families of modules, in the order they are offered, with the traits that belong to each. */
const FAMILIES = [
  { id: "lights", label: t("Lumières"), traits: ["light"] },
  { id: "plugs", label: t("Prises"), traits: ["switch.relay"] },
  { id: "covers", label: t("Volets"), traits: ["cover.position"] },
  {
    id: "climate",
    label: t("Climat"),
    traits: ["climate.zone", "climate.heater", "fan", "ventilation.unit"],
  },
  {
    id: "energy",
    label: t("Énergie"),
    traits: [
      "energy.power",
      "energy.battery",
      "solar.inverter",
      "solar.forecast",
      "ev.charger",
    ],
  },
  { id: "cameras", label: t("Caméras"), traits: ["camera"] },
  {
    id: "media",
    label: t("Son et TV"),
    traits: ["media.tv", "media.player", "media.catalog", "audio.deck"],
  },
  {
    id: "sensors",
    label: t("Capteurs"),
    traits: [
      "environment.sensor",
      "sensor.contact",
      "sensor.motion",
      "sensor.presence",
      "sensor.leak",
      "sensor.smoke",
    ],
  },
  {
    id: "services",
    label: t("Services"),
    traits: ["calendar.agenda", "calendar.day"],
  },
  { id: "other", label: t("Autres"), traits: [] },
] as const

export type Family = (typeof FAMILIES)[number]["id"]

export const MODULE_FAMILIES: { id: Family; label: string }[] = FAMILIES.map(
  ({ id, label }) => ({ id, label })
)

/** Those whose traits say nothing of what they are for. */
const KNOWN: Record<string, Family> = {
  electricity_maps: "energy",
  internet: "services",
}

const isDriver = (m: ModuleManifest) => m.roles.includes("driver")

/** A module whose source comes with its linked account (never added by hand). */
export const withAccount = (m: ModuleManifest | undefined) =>
  !!m && isDriver(m) && m.roles.includes("account")

/** An account that only serves a local module (its key, its token): set where that module is. */
export const onlyAccount = (m: ModuleManifest | undefined) =>
  !!m && m.roles.length > 0 && m.roles.every((r) => r === "account")

/** The hardware to tell of a module: nothing for an account whose only « model » is its own name. */
export function modelsToTell(m: ModuleManifest): string[] {
  const models = m.models ?? []
  const repeated =
    m.roles.includes("account") &&
    models.length === 1 &&
    models[0].startsWith(m.name.fr) &&
    !/\d/.test(models[0])
  return repeated ? [] : models
}

/**
 * A list of electricity prices that asks nothing: on by default for the choice of the contract, it
 * is only of use to the home whose contract is one of its offers.
 */
export const onlyPrices = (m: ModuleManifest | undefined) =>
  !!m &&
  m.roles.every((r) => r === "service") &&
  !!m.provides?.services?.length &&
  m.provides.services.every((s) => s.startsWith("tariff."))

/** What a module is for, by what its devices do; a gateway of everything is in several. */
export function familiesOf(m: ModuleManifest): Family[] {
  const known = KNOWN[m.id]
  if (known) return [known]
  const traits = (m.provides?.traits ?? []).map((x) => x.split("@")[0])
  const found = FAMILIES.filter((f) =>
    f.traits.some((x) => traits.includes(x))
  ).map((f) => f.id)
  if (found.length) return found
  if (
    m.provides?.services?.some(
      (x) => x.startsWith("tariff.") || x.startsWith("energy.")
    )
  )
    return ["energy"]
  return isDriver(m) ? ["other"] : ["services"]
}

/** A module that can be added. */
export type CatalogEntry = {
  id: string
  manifest: ModuleManifest
  families: Family[]
  /** Already used here. */
  used: boolean
  /** Not on this server yet: where it is installed from. */
  install?: LibraryModule
}

/** Lower case, without accents: « Météo » is found by « meteo ». */
export const plain = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()

const wordsOf = (query: string) => plain(query).split(/\s+/).filter(Boolean)

/** Whether a module answers every word searched: its name, what it is, the hardware it drives. */
export function matches(m: ModuleManifest, words: string[]) {
  const text = plain(
    [
      m.id,
      ...Object.values(m.name),
      ...Object.values(m.description ?? {}),
      ...(m.models ?? []),
    ].join(" ")
  )
  return words.every((w) => text.includes(w))
}

/** Whether an account or a service is in use: linked, or a service that asks nothing and is on. */
export const inUse = (a: AccountView) =>
  a.service ? a.enabled : a.connected || a.state === "pending"

/**
 * Everything that can be added, by name: the modules of this server, then those of the library that
 * work with it. An account that only serves a local module is not one of them.
 */
export function catalog(
  modules: ModuleView[],
  library: LibraryModule[],
  accounts: AccountView[],
  sources: SourceView[],
  /** The modules whose prices a contract of this server uses. */
  prices: ReadonlySet<string>
): CatalogEntry[] {
  const offered = (m: ModuleManifest) => !m.internal && !onlyAccount(m)
  const used = (m: ModuleManifest) =>
    onlyPrices(m)
      ? prices.has(m.id)
      : sources.some((s) => s.driver === m.id) ||
        accounts.some((a) => a.kind === m.id && inUse(a))
  const here = new Set(modules.map((m) => m.id))
  const list: CatalogEntry[] = modules
    .filter((m) => offered(m.manifest))
    .map((m) => ({
      id: m.id,
      manifest: m.manifest,
      families: familiesOf(m.manifest),
      used: used(m.manifest),
    }))
  // The same module in two sources is offered once, from Breezone's own library first.
  const official = [...library].sort(
    (a, b) => Number(b.repository.official) - Number(a.repository.official)
  )
  for (const m of official) {
    if (here.has(m.id) || !m.fits || !offered(m.manifest)) continue
    here.add(m.id)
    list.push({
      id: m.id,
      manifest: m.manifest,
      families: familiesOf(m.manifest),
      used: false,
      install: m,
    })
  }
  return list.sort((a, b) =>
    a.manifest.name[lang()].localeCompare(b.manifest.name[lang()], lang())
  )
}

/** An entry a search found, and the hardware it drives that answers it (« VELUX » by HomeKit). */
export type Hit = { entry: CatalogEntry; model?: string }

/**
 * The entries of a family that answer a search: those found by their name first; in a family, the
 * modules made for it before the gateways of everything.
 */
export function search(
  entries: CatalogEntry[],
  query: string,
  family: Family | null
): Hit[] {
  const words = wordsOf(query)
  const inFamily = family
    ? entries
        .filter((e) => e.families.includes(family))
        .sort((a, b) => a.families.length - b.families.length)
    : entries
  if (!words.length) return inFamily.map((entry) => ({ entry }))
  const all = (text: string) => words.every((w) => plain(text).includes(w))
  const named: Hit[] = []
  const others: Hit[] = []
  for (const entry of inFamily) {
    if (all(entry.manifest.name[lang()])) named.push({ entry })
    else if (matches(entry.manifest, words))
      others.push({ entry, model: entry.manifest.models?.find(all) })
  }
  return [...named, ...others]
}
