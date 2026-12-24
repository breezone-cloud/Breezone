import { useState } from "react"
import { Link } from "react-router"
import { useQuery } from "@tanstack/react-query"
import { Settings2, SlidersHorizontal, WifiOff } from "lucide-react"
import { api, currentUser, type DeviceView } from "@/lib/api"
import { brand } from "@/lib/brands"
import { useDeviceHistories, useOutdoor } from "@/lib/device-history"
import { deviceType, DeviceTypeIcon } from "@/lib/device-icons"
import { dateTime, kwh, relativeTime } from "@/lib/format"
import { fieldOf, fieldText, traitOf } from "@/lib/generic-device"
import { lang, t } from "@/lib/i18n"
import { deviceCharts, measuresOf } from "@/lib/measures"
import { periodsFor, type HistoryPeriod } from "@/lib/periods"
import { TRAIT } from "@/lib/traits.generated"
import { GenericControls } from "@/components/generic-controls"
import { MeasureChart, type MeasureCurve } from "@/components/measure-chart"
import { PeriodPicker } from "@/components/period-picker"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Button } from "@/components/ui/button"
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet"
import { useOverview } from "./context"
import { look, TYPE_PAGE } from "./device-look"

const LOOK: Record<string, string> = {
  room_temp: "var(--heat)",
  temperature: "var(--heat)",
  setpoint: "var(--primary)",
  humidity: "var(--cool)",
  power: "var(--warning)",
}
const PALETTE = ["--fan", "--dry", "--chart-2", "--chart-1", "--chart-5"].map(
  (c) => `var(${c})`
)

/** A device: what it is now, its measures over time, and the way to its commands and settings. */
export function DeviceSheet({
  d,
  onClose,
}: {
  d: DeviceView
  onClose: () => void
}) {
  const { rooms, traits, today, installation } = useOverview()
  const [chosen, setPeriod] = useState<HistoryPeriod>("24h")
  const measures = measuresOf(d, traits)
  const drawn = measures.length ? [d] : []
  const histories = useDeviceHistories(drawn, chosen)
  const history = histories.of.get(d.id)
  // From the day, already read: the periods stay while a longer one is loading.
  const day = useDeviceHistories(drawn, "24h")
  const periods = periodsFor(day.oldest, day.now)
  const last = useQuery({
    queryKey: ["device-last", d.id],
    queryFn: () => api.deviceHistoryOver(d.id, 1, 300),
    enabled: d.available && measures.length > 0,
    refetchInterval: 60_000,
  })
  const climate = measures.some(
    (m) => m.key === "temperature" && !d.traits.includes(TRAIT.solarInverter)
  )
  const outdoor = useOutdoor(chosen, installation?.id, climate)
  const room = rooms.find((r) => r.id === d.room_id)
  const type = deviceType(d).id
  const latest = (series: Record<string, [number, number][]> | undefined) =>
    Math.max(0, ...measures.map((m) => series?.[m.field]?.at(-1)?.[0] ?? 0)) ||
    null
  const seen = latest(d.available ? last.data?.series : history?.series)

  // Without a page of its own: its commands are here.
  const generic =
    d.available && ["other", "speaker", "tv"].includes(type) && d.can_control
  // Now, or the last values known of a device that does not answer.
  const state = (d.state ?? {}) as Record<string, unknown>
  const tiles: { label: string; value: string }[] = []
  for (const id of d.traits)
    for (const f of traitOf(traits, id)?.state ?? []) {
      // Its command tells it already.
      if (generic && measures.some((m) => m.field === f.name && m.extra))
        continue
      const label = f.label[lang()]
      if (tiles.some((x) => x.label === label)) continue
      if (f.unit === "kWh" || !["number", "integer"].includes(f.type)) continue
      if (f.history === false && f.name !== "battery") continue
      const value = d.available
        ? state[f.name]
        : history?.series[f.name]?.at(-1)?.[1]
      const text = fieldText(fieldOf(f, d.state), value)
      if (text) tiles.push({ label, value: text })
    }
  const energy = today?.totals.devices?.find((x) => x.device_id === d.id)
  if (energy && d.traits.includes(TRAIT.energyMeter))
    tiles.push({
      label: t("Aujourd'hui"),
      value: kwh(Math.max(energy.energy_in, energy.energy_out)),
    })
  const words = d.available ? look(d, traits) : null

  let spare = 0
  // A measure without a reading takes no axis nor chart. Judged on the day too: the charts stay
  // while a longer period is loading.
  const read = measures.filter((m) =>
    [history, day.of.get(d.id)].some((h) => h?.series[m.field]?.length)
  )
  const charts = deviceCharts(read.length ? read : measures.slice(0, 1)).map(
    (group) =>
      group.map((m): MeasureCurve => ({
        id: m.field,
        label: m.label,
        unit: m.unit,
        color: LOOK[m.field] ?? PALETTE[spare++ % PALETTE.length],
        points: history?.series[m.field] ?? [],
        dashed: m.setpoint,
        step: m.setpoint,
      }))
  )

  const page = type === "switch" ? `/prises?device=${d.id}` : TYPE_PAGE[type]
  return (
    <Sheet open onOpenChange={(open) => !open && onClose()}>
      <SheetContent className="gap-0 overflow-y-auto data-[side=right]:w-full data-[side=right]:sm:max-w-lg">
        <SheetHeader className="pr-12">
          <SheetTitle className="flex items-center gap-2">
            <DeviceTypeIcon
              of={deviceType(d)}
              className="size-5 shrink-0 text-muted-foreground"
              aria-hidden
            />
            <span className="min-w-0 truncate">{d.name}</span>
          </SheetTitle>
          <SheetDescription>
            {[room?.name, brand(d.source), words?.text]
              .filter(Boolean)
              .join(" · ")}
          </SheetDescription>
        </SheetHeader>
        <div className="grid min-w-0 grid-cols-1 gap-5 px-4 pb-6">
          {!d.available && (
            <Alert>
              <WifiOff />
              <AlertDescription>
                {seen
                  ? t("Ne répond plus. Dernier relevé : {date}.", {
                      date: dateTime(seen),
                    })
                  : t("Ne répond plus.")}
              </AlertDescription>
            </Alert>
          )}
          {tiles.length > 0 && (
            <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3">
              {tiles.map((x) => (
                <div
                  key={x.label}
                  className="min-w-0 rounded-2xl bg-muted/50 px-4 py-3"
                >
                  <div className="tabular truncate text-xl font-semibold">
                    {x.value}
                  </div>
                  <div className="truncate text-xs text-muted-foreground">
                    {x.label}
                  </div>
                </div>
              ))}
            </div>
          )}
          {generic && <GenericControls d={d} />}
          {measures.length > 0 && (
            <section className="grid min-w-0 gap-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h3 className="font-heading font-semibold">
                  {t("Historique")}
                </h3>
                <PeriodPicker
                  value={chosen}
                  periods={periods}
                  onChange={setPeriod}
                />
              </div>
              {charts.map((curves) => (
                <MeasureChart
                  key={curves[0].id}
                  curves={
                    outdoor.length > 0 && curves.some((c) => c.unit === "°C")
                      ? [
                          ...curves,
                          {
                            id: "outdoor",
                            label: t("Extérieur"),
                            unit: "°C",
                            color: "var(--chart-5)",
                            points: outdoor,
                            dashed: true,
                            off: true,
                          },
                        ]
                      : curves
                  }
                  period={chosen}
                  now={histories.now}
                  loading={histories.loading}
                />
              ))}
            </section>
          )}
          {d.available && seen && (
            <p className="text-sm text-muted-foreground">
              {t("Dernier relevé {when}", { when: relativeTime(seen) })}
            </p>
          )}
          <div className="flex flex-wrap gap-2">
            {page && (
              <Button asChild variant="outline" size="sm">
                <Link to={page}>
                  <SlidersHorizontal /> {t("Ouvrir ses commandes")}
                </Link>
              </Button>
            )}
            {currentUser()?.role === "admin" && d.node_id === undefined && (
              <Button asChild variant="outline" size="sm">
                <Link to="/settings?tab=home&part=rooms">
                  <Settings2 /> {t("Réglages de l'appareil")}
                </Link>
              </Button>
            )}
          </div>
        </div>
      </SheetContent>
    </Sheet>
  )
}
