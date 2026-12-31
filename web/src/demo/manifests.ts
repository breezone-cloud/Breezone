// The manifest of every module, in one file of the build.
import type { ModuleManifest, UiPage } from "@/lib/api"

export type Manifest = ModuleManifest & { pages?: Omit<UiPage, "module">[] }

export const manifests = Object.values(
  import.meta.glob<Manifest>("../../../modules/*/manifest.json", {
    eager: true,
    import: "default",
  })
).sort((a, b) => a.id.localeCompare(b.id))
