import { describe, expect, it } from "vitest"
import type {
  AccountView,
  LibraryModule,
  ModuleManifest,
  ModuleView,
  SourceView,
} from "@/lib/api"
import {
  catalog,
  familiesOf,
  modelsToTell,
  onlyAccount,
  search,
} from "@/lib/module-catalog"

const manifest = (
  id: string,
  roles: ModuleManifest["roles"],
  more: Partial<ModuleManifest> = {}
): ModuleManifest => ({
  id,
  version: "1.0.0",
  name: { fr: id, en: id, es: id },
  roles,
  ...more,
})
const module = (m: ModuleManifest) => ({ id: m.id, manifest: m }) as ModuleView
const published = (m: ModuleManifest, fits: string | null, official = true) =>
  ({
    id: m.id,
    manifest: m,
    fits,
    repository: { id: official ? 1 : 2, name: "x", official },
  }) as LibraryModule
const account = (kind: string, more: Partial<AccountView>) =>
  ({ kind, state: "none", enabled: true, ...more }) as AccountView
const ids = (l: { id: string }[]) => l.map((x) => x.id)

const hue = manifest("hue", ["driver"], {
  provides: { traits: ["light@1.2"] },
})
const homekit = manifest("homekit", ["driver"], {
  provides: { traits: ["light@1.2", "cover.position@1.0", "camera@1.0"] },
  models: ["VELUX KIX 300", "Legrand"],
})
const meross = manifest("meross", ["driver"], {
  provides: { traits: ["switch.relay@1.0"] },
  requires: { accounts: ["meross_cloud"] },
})
const merossCloud = manifest("meross_cloud", ["account"])
const weather = manifest("weather", ["service"], {
  provides: { services: ["weather.forecast@1.0"] },
})
const rte = manifest("rte", ["account", "service"], {
  provides: { services: ["tariff.day_color@1.0"] },
})
const edf = manifest("edf", ["service"], {
  provides: { services: ["tariff.offers@1.0", "tariff.day_color@1.0"] },
})
const octopus = manifest("octopus", ["service"], {
  provides: { services: ["tariff.offers@1.0"] },
})
const vacuum = manifest("vacuum", ["account", "driver"], {
  provides: { traits: ["vacuum@1.0"] },
})

describe("the families of a module", () => {
  it("follow what its devices do", () => {
    expect(familiesOf(hue)).toEqual(["lights"])
    expect(familiesOf(homekit)).toEqual(["lights", "covers", "cameras"])
  })
  it("follow what a service gives", () => {
    expect(familiesOf(weather)).toEqual(["services"])
    expect(familiesOf(rte)).toEqual(["energy"])
  })
  it("leave hardware of no family in the others", () => {
    expect(familiesOf(vacuum)).toEqual(["other"])
  })
})

describe("the models told", () => {
  const told = (roles: ModuleManifest["roles"], ...models: string[]) =>
    modelsToTell(manifest("Plex", roles, { models }))

  it("leave out an account that only repeats its name", () => {
    expect(told(["account", "driver"], "Plex Media Server")).toEqual([])
  })
  it("keep the hardware of an account, and that of a local module", () => {
    expect(told(["account", "driver"], "Plex S5 à S8")).toHaveLength(1)
    expect(told(["account", "driver"], "Plex A", "Plex B")).toHaveLength(2)
    expect(told(["driver"], "Plex")).toHaveLength(1)
  })
})

describe("the catalog", () => {
  it("leaves out what is internal and the accounts of a local module", () => {
    const list = catalog(
      [
        meross,
        merossCloud,
        manifest("core", ["service"], { internal: true }),
      ].map(module),
      [],
      [],
      [],
      new Set()
    )
    expect(ids(list)).toEqual(["meross"])
    expect(onlyAccount(merossCloud)).toBe(true)
    expect(onlyAccount(rte)).toBe(false)
  })

  it("adds the modules of the library that work here, once", () => {
    const list = catalog(
      [module(hue)],
      [
        published(hue, "1.1.0"),
        published(meross, "1.0.0", false),
        published(meross, "1.0.0"),
        published(vacuum, null),
      ],
      [],
      [],
      new Set()
    )
    expect(ids(list)).toEqual(["hue", "meross"])
    expect(list[0].install).toBeUndefined()
    expect(list[1].install?.repository.official).toBe(true)
  })

  it("tells those in use: a source, a linked account, a service that is on", () => {
    const used = (accounts: AccountView[], sources: { driver: string }[]) =>
      catalog(
        [hue, rte, weather].map(module),
        [],
        accounts,
        sources as SourceView[],
        new Set()
      )
        .filter((e) => e.used)
        .map((e) => e.id)
    expect(used([], [{ driver: "hue" }])).toEqual(["hue"])
    expect(
      used([account("weather", { service: true, connected: true })], [])
    ).toEqual(["weather"])
    expect(
      used(
        [
          account("weather", {
            service: true,
            connected: true,
            enabled: false,
          }),
          account("rte", { service: false, connected: false }),
        ],
        []
      )
    ).toEqual([])
    // Switched off, a linked account is still there.
    expect(
      used(
        [account("rte", { service: false, connected: true, enabled: false })],
        []
      )
    ).toEqual(["rte"])
  })

  it("counts a list of prices as used by the contract only", () => {
    const list = catalog(
      [edf, octopus].map(module),
      [],
      ["edf", "octopus"].map((k) =>
        account(k, { service: true, connected: true })
      ),
      [],
      new Set(["edf"])
    )
    expect(list.map((e) => e.used)).toEqual([true, false])
  })
})

describe("the search", () => {
  const entries = catalog(
    [homekit, hue, meross].map(module),
    [],
    [],
    [],
    new Set()
  )

  it("finds a module by the hardware it drives, and says which", () => {
    expect(search(entries, "vélux", null)).toEqual([
      { entry: entries[0], model: "VELUX KIX 300" },
    ])
  })
  it("puts the modules of a family before the gateways", () => {
    expect(search(entries, "", "lights").map((h) => h.entry.id)).toEqual([
      "hue",
      "homekit",
    ])
  })
  it("keeps to the family chosen", () => {
    expect(search(entries, "meross", "lights")).toEqual([])
  })
})
