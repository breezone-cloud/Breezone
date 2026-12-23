import type { DeviceView, TraitInfo } from "@/lib/api"
import { fieldOf, traitOf } from "@/lib/generic-device"
import { lang, t } from "@/lib/i18n"
import { TRAIT } from "@/lib/traits.generated"

/** A number of a device drawn over time. */
export type Measure = {
  field: string
  /** The measures of several devices with the same key go on one chart ("room_temp" too is a
   * temperature). */
  key: string
  label: string
  unit: string
  /** What is asked, drawn dashed beside what is measured. */
  setpoint: boolean
  /** Shown on a room only when asked: what is commanded (a brightness, a volume), or a detail. */
  extra: boolean
}

const TEMPERATURE = "temperature"
const DETAILS = [
  "battery",
  "voltage",
  "current",
  "power_a",
  "power_b",
  "power_c",
  "pressure",
  "illuminance",
]

/** The measures of a device kept in history: not its energy counters, which only ever rise. */
export function measuresOf(
  d: Pick<DeviceView, "traits" | "state">,
  traits: TraitInfo[]
): Measure[] {
  const out: Measure[] = []
  for (const id of d.traits) {
    const trait = traitOf(traits, id)
    if (!trait) continue
    const commanded = new Set(
      trait.actions.flatMap((a) => a.params.map((p) => p.name))
    )
    for (const f of trait.state) {
      if (f.type !== "number" && f.type !== "integer") continue
      if (f.history === false || f.unit === "kWh") continue
      if (out.some((m) => m.field === f.name)) continue
      const unit = fieldOf(f, d.state).unit ?? ""
      const setpoint = f.name === "setpoint"
      out.push({
        field: f.name,
        key:
          f.name === "room_temp" || setpoint
            ? TEMPERATURE
            : f.name === "value"
              ? `value ${unit}`
              : f.name,
        label: f.label[lang()],
        unit,
        setpoint,
        extra: !setpoint && (commanded.has(f.name) || DETAILS.includes(f.name)),
      })
    }
  }
  return out
}

/** The measures of a device by unit: one chart with an axis on each side for two units, a chart
 * per unit beyond. */
export function deviceCharts(measures: Measure[]): Measure[][] {
  const units = [...new Set(measures.map((m) => m.unit))]
  if (units.length <= 2) return measures.length ? [measures] : []
  return units.map((u) => measures.filter((m) => m.unit === u))
}

export type RoomChart<D> = {
  key: string
  label: string
  unit: string
  extra: boolean
  lines: { device: D; measure: Measure }[]
}

/** The charts of a room: one per measure, a line per device that has it. */
export function roomCharts<
  D extends Pick<DeviceView, "id" | "name" | "traits" | "state">,
>(devices: D[], traits: TraitInfo[]): RoomChart<D>[] {
  const charts = new Map<string, RoomChart<D>>()
  for (const device of devices) {
    // The temperature of an inverter is its own, not that of the room.
    const inverter = device.traits.includes(TRAIT.solarInverter)
    for (const measure of measuresOf(device, traits)) {
      if (inverter && measure.key === TEMPERATURE) continue
      const chart = charts.get(measure.key)
      if (chart) chart.lines.push({ device, measure })
      else
        charts.set(measure.key, {
          key: measure.key,
          label: measure.key === TEMPERATURE ? t("Température") : measure.label,
          unit: measure.unit,
          extra: measure.extra,
          lines: [{ device, measure }],
        })
    }
  }
  const all = [...charts.values()].map((c) =>
    c.key.startsWith("value ")
      ? {
          ...c,
          label:
            c.lines.length === 1
              ? c.lines[0].device.name
              : c.unit
                ? t("Mesures en {unit}", { unit: c.unit })
                : t("Autres mesures"),
        }
      : c
  )
  // « Intensité » is that of a lamp and that of a current: their unit tells them apart.
  const named = all.map((c) =>
    c.unit && all.some((o) => o !== c && o.label === c.label)
      ? { ...c, label: `${c.label} (${c.unit})` }
      : c
  )
  const rank = (c: RoomChart<D>) => {
    const i = [TEMPERATURE, "humidity", "co2", "power"].indexOf(c.key)
    return i < 0 ? 9 : i
  }
  return named.sort((a, b) => rank(a) - rank(b))
}
