import type { DeviceView, MeasureRole, Room } from "@/lib/api"
import { t } from "@/lib/i18n"
import { isInverter } from "@/lib/solar"
import { TRAIT } from "@/lib/traits.generated"

/**
 * What a line of a meter measures, as one answer: "grid", "grid_backup", "solar", "solar:<id>" (a
 * production of that inverter), "battery", "other" (a consumption of nothing listed), "d:<id>" (of
 * that device), "r:<id>" (of that room), or "none" (left out of the energy page).
 */
export type LineChoice = string

export const isCharger = (d: DeviceView | undefined) =>
  !!d?.traits.includes(TRAIT.evCharger)

/** A plain measure (a line of a meter), not a device that also measures itself. */
export const isLine = (d: DeviceView) =>
  d.kind === "energy.power" && !isInverter(d) && !isCharger(d)

export function choiceOf(d: DeviceView): LineChoice {
  switch (d.role) {
    case null:
      return "none"
    case "solar":
      return d.measures.device_id ? `solar:${d.measures.device_id}` : "solar"
    case "consumption":
      return d.measures.device_id
        ? `d:${d.measures.device_id}`
        : d.measures.room_id
          ? `r:${d.measures.room_id}`
          : "other"
    default:
      return d.role
  }
}

/** What to save for a choice. */
export function inputOf(choice: LineChoice): {
  role: MeasureRole | null
  measures_device_id: number | null
  measures_room_id: number | null
} {
  const id = (prefix: string) =>
    choice.startsWith(prefix) ? Number(choice.slice(prefix.length)) : null
  const role: MeasureRole | null =
    choice === "none"
      ? null
      : choice.startsWith("solar")
        ? "solar"
        : choice === "other" || /^[dr]:/.test(choice)
          ? "consumption"
          : (choice as MeasureRole)
  return {
    role,
    measures_device_id: id("solar:") ?? id("d:"),
    measures_room_id: id("r:"),
  }
}

/** The devices a line may measure the consumption of. */
export function measurable(line: DeviceView, devices: DeviceView[]) {
  return devices.filter(
    (d) =>
      d.id !== line.id &&
      !isLine(d) &&
      !isInverter(d) &&
      // One that counts by itself (a charger does) is counted through the line instead.
      (d.role === null || d.id === line.measures.device_id)
  )
}

const plain = (s: string) =>
  s.normalize("NFD").replace(/\p{M}/gu, "").trim().toLowerCase()

/** The device that bears the name of the line, if it is not yet what it measures. */
export function suggestion(line: DeviceView, devices: DeviceView[]) {
  const name = plain(line.name)
  const found = measurable(line, devices).find((d) => plain(d.name) === name)
  return found && found.id !== line.measures.device_id ? found : undefined
}

/** Where the line shows on the energy page, in words; `shown` false when it does not. */
export function lineStatus(
  line: DeviceView,
  devices: DeviceView[],
  rooms: Room[]
): { shown: boolean; text: string; note?: string } {
  const target = devices.find((d) => d.id === line.measures.device_id)
  switch (line.role) {
    case "grid":
      return { shown: true, text: t("Dans Énergie : l'électricité du réseau") }
    case "grid_backup":
      return {
        shown: true,
        text: t("Dans Énergie : comble les jours où le réseau manque"),
      }
    case "solar":
      return {
        shown: true,
        text: target
          ? t("Dans Énergie : la production de {name}", { name: target.name })
          : t("Dans Énergie : la production solaire"),
      }
    case "battery":
      return { shown: true, text: t("Dans Énergie : la batterie") }
    case "consumption": {
      const room = rooms.find((r) => r.id === line.measures.room_id)
      const name =
        line.measures.label ?? target?.name ?? room?.name ?? line.name
      return {
        shown: true,
        text: t("Dans Énergie, case « {name} »", { name }),
        note: isCharger(target)
          ? t("« {name} » est compté une seule fois, par cette ligne.", {
              name: target!.name,
            })
          : undefined,
      }
    }
    default:
      return { shown: false, text: t("Pas affichée dans Énergie") }
  }
}

/** The lines that measure something the energy page does not show. */
export const untracked = (devices: DeviceView[]) =>
  devices.filter((d) => isLine(d) && d.role === null && d.available)
