// The catalog of the demonstration, read from the sources of the repository when it is built: the
// contracts of the traits and the manifests of the modules.
import type {
  DriverInfo,
  LibraryModule,
  ModuleView,
  TraitInfo,
  UiPage,
} from "@/lib/api"
import { SOURCES } from "@/demo/home"
import { lang } from "@/lib/i18n"

export const traits: TraitInfo[] = Object.values(
  import.meta.glob<TraitInfo>("../../../server/contracts/traits/*.json", {
    eager: true,
    import: "default",
  })
)

// Read once a page needs them: there are more than two hundred.
const manifests = async () => (await import("@/demo/manifests")).manifests

const used = new Set<string>(SOURCES.map(([driver]) => driver))

export const pages = async (): Promise<UiPage[]> =>
  (await manifests())
    .filter((m) => used.has(m.id))
    .flatMap((m) => (m.pages ?? []).map((p) => ({ module: m.id, ...p })))

export const modules = async (): Promise<ModuleView[]> =>
  (await manifests())
    .filter((m) => used.has(m.id))
    .map((manifest) => ({
      id: manifest.id,
      version: manifest.version,
      origin: "library",
      enabled: true,
      state: "installed",
      last_error: null,
      sources: 1,
      loaded: true,
      manifest,
    }))

export const library = async () => ({
  modules: (await manifests())
    .filter((m) => !m.internal)
    .map((manifest): LibraryModule => ({
      id: manifest.id,
      repository: { id: 1, name: "Breezone", official: true },
      manifest,
      installed: used.has(manifest.id) ? manifest.version : null,
      fits: manifest.version,
      reasons: [],
    })),
  unreadable: [],
})

export const drivers = async (): Promise<DriverInfo[]> =>
  (await manifests())
    .filter((m) => used.has(m.id) && m.roles.includes("driver"))
    .map((m) => ({
      id: m.id,
      label: m.name[lang()],
      provides: m.provides?.traits ?? [],
      models: m.models ?? [],
      config: (m.config ?? []).map((c) => ({
        name: c.name,
        type: c.type,
        optional: !!c.optional,
        label: c.label[lang()],
        ...(c.help ? { help: c.help[lang()] } : {}),
        ...(c.choices
          ? {
              choices: c.choices.map((x) => ({
                value: x.value,
                label: x.label[lang()],
              })),
            }
          : {}),
        ...(c.lines ? { lines: true } : {}),
      })),
    }))
