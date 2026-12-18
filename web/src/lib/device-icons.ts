import { createElement } from "react"
import type { LucideIcon, LucideProps } from "lucide-react"
import { CloudSun, House, Sparkles } from "lucide-react"
import type { DeviceView } from "@/lib/api"
import {
  KIND_META,
  KINDS,
  PAGE_TRAITS,
  TRAIT_KINDS,
  type KindId,
} from "@/lib/traits.generated"
import { lang, t } from "@/lib/i18n"
import { uiIcon } from "@/lib/ui-icons"

/** A type of device, as lists group them (same icons as the menu). */
export type DeviceType = { id: string; label: string; icon: LucideIcon }

/** In the order of `KINDS`, with the words and icons of contracts/ui.json. */
export const TYPES: DeviceType[] = KIND_META.map((k) => ({
  id: k.id,
  label: k.label[lang()],
  icon: uiIcon(k.icon),
}))

/** The name of a trait without its version: `light@1` → `light`. */
export const traitName = (id: string) => id.split("@")[0]

/** Whether the device has the trait, whatever its version (for what is shown, not for its state). */
export const hasTrait = (d: Pick<DeviceView, "traits">, name: string) =>
  d.traits.some((id) => traitName(id) === name)

/** Whether one of the devices gives the page (`PAGE_TRAITS`): a trait of a new version still does. */
export const givesPage = (
  devices: Pick<DeviceView, "traits">[] | undefined,
  page: string
) =>
  !!devices?.some((d) => (PAGE_TRAITS[page] ?? []).some((n) => hasTrait(d, n)))

/** What is not a device in the lists of the automations: the home as a whole, the scenes. */
export const HOME_TYPE: DeviceType = {
  id: "home",
  label: t("Maison"),
  icon: House,
}
export const WEATHER_TYPE: DeviceType = {
  id: "weather",
  label: t("Météo"),
  icon: CloudSun,
}
export const SCENE_TYPE: DeviceType = {
  id: "scene",
  label: t("Scènes"),
  icon: Sparkles,
}

/**
 * The type of a device: its kind when it names one (a shutter, a window…), else the first type in
 * list order among those of its traits (`ui.kind` in the catalog), else « other ».
 */
export function deviceType(d: Pick<DeviceView, "kind" | "traits">): DeviceType {
  const direct = TYPES.find((x) => x.id === d.kind && x.id !== "other")
  if (direct) return direct
  const kinds = [d.kind, ...d.traits.map(traitName)]
    .map((name) => TRAIT_KINDS[name])
    .filter((k): k is string => !!k)
  const order = (id: string) => {
    const i = KINDS.indexOf(id as KindId)
    return i < 0 ? KINDS.length : i
  }
  const id = kinds.sort((a, b) => order(a) - order(b))[0] ?? "other"
  return TYPES.find((x) => x.id === id) ?? TYPES[TYPES.length - 1]
}

/** The order of the types in a list. */
export function typeOrder(type: DeviceType) {
  return TYPES.indexOf(type)
}

/** The icon of a type of device, as a component declared once. */
export function DeviceTypeIcon({
  of,
  ...props
}: { of: DeviceType } & LucideProps) {
  return createElement(of.icon, props)
}
