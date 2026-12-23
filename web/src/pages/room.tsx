import { useState } from "react"
import { Link, useParams } from "react-router"
import { useQueries } from "@tanstack/react-query"
import { ArrowLeft, Info, Plus } from "lucide-react"
import { api, type DeviceView } from "@/lib/api"
import { useDeviceHistories, useOutdoor } from "@/lib/device-history"
import { t, tn } from "@/lib/i18n"
import { measuresOf, roomCharts, type RoomChart } from "@/lib/measures"
import { periodsFor, type HistoryPeriod } from "@/lib/periods"
import { RoomIcon } from "@/lib/room-icons"
import { TRAIT } from "@/lib/traits.generated"
import { PageHeader } from "@/components/app-shell"
import { MeasureChart, type MeasureCurve } from "@/components/measure-chart"
import { OverviewContext } from "@/components/overview/context"
import { DeviceLine } from "@/components/overview/device-line"
import { useHomeData } from "@/components/overview/home-data"
import { shown, zoneOf } from "@/components/overview/model"
import { PeriodPicker } from "@/components/period-picker"
import { Button } from "@/components/ui/button"
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card"
import { Skeleton } from "@/components/ui/skeleton"

/** A device keeps its colour on every chart of the room. */
const COLORS = [
  "var(--heat)",
  "var(--fan)",
  "var(--cool)",
  "var(--success)",
  "var(--warning)",
  "var(--primary)",
  "var(--dry)",
]

/** A room: its devices, and a chart per measure with a curve per device. */
export function RoomPage() {
  const id = Number(useParams().id)
  const home = useHomeData()
  const room = home.page.rooms.find((r) => r.id === id)
  const devices = home.mine
    .filter((d) => d.room_id === id)
    .filter(
      (d) =>
        shown(d) ||
        (!d.traits.includes(TRAIT.solarPanel) &&
          measuresOf(d, home.page.traits).length > 0)
    )
    .sort((a, b) => a.position - b.position || a.name.localeCompare(b.name))
  const back = (
    <Link
      to="/maison"
      className="mb-2 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground"
    >
      <ArrowLeft className="size-4" /> {t("Vue d'ensemble")}
    </Link>
  )
  if (!room)
    return (
      <>
        {back}
        {home.loading || !home.roomsRead ? (
          <Skeleton className="h-72 w-full rounded-3xl" />
        ) : (
          <p className="text-sm text-muted-foreground">
            {t("Cette pièce n'est pas dans cette maison.")}
          </p>
        )}
      </>
    )
  return (
    <OverviewContext.Provider value={home.page}>
      {back}
      {/* Another room: its own period and charts asked. */}
      <RoomDetail
        key={room.id}
        title={
          <span className="inline-flex items-center gap-2.5">
            <RoomIcon
              room={room}
              className="size-6 text-muted-foreground"
              aria-hidden
            />
            {room.name}
          </span>
        }
        devices={devices}
        traits={home.page.traits}
        installationId={home.installation?.id}
      />
    </OverviewContext.Provider>
  )
}

function RoomDetail({
  title,
  devices,
  traits,
  installationId,
}: {
  title: React.ReactNode
  devices: DeviceView[]
  traits: Parameters<typeof roomCharts>[1]
  installationId: number | undefined
}) {
  const [period, setPeriod] = useState<HistoryPeriod>("24h")
  const [asked, setAsked] = useState<ReadonlySet<string>>(new Set())
  const measured = devices.filter((d) => measuresOf(d, traits).length > 0)
  const histories = useDeviceHistories(measured, period)
  // The periods offered come from the day, already read, and from the zones, which tell apart
  // how far back they go.
  const day = useDeviceHistories(measured, "24h")
  const zones = useQueries({
    queries: measured
      .map(zoneOf)
      .filter((z) => z !== undefined)
      .map((z) => ({
        queryKey: ["history-range", z.installation_id, z.system_id, z.zone_id],
        queryFn: () => api.historyRange(z),
        staleTime: 3_600_000,
      })),
  })
  const starts = [day.oldest, ...zones.map((z) => z.data?.oldest)].filter(
    (v): v is number => typeof v === "number"
  )
  const periods = periodsFor(
    starts.length ? Math.min(...starts) : null,
    day.now
  )
  const charts = roomCharts(measured, traits)
  const outdoor = useOutdoor(
    period,
    installationId,
    charts.some((c) => c.key === "temperature")
  )
  const pointsOf = (l: RoomChart<DeviceView>["lines"][number]) =>
    histories.of.get(l.device.id)?.series[l.measure.field] ?? []
  // Judged on the day too: a chart stays while a longer period is loading.
  const withPoints = charts.filter((c) =>
    c.lines.some(
      (l) =>
        pointsOf(l).length > 0 ||
        (day.of.get(l.device.id)?.series[l.measure.field]?.length ?? 0) > 0
    )
  )
  // The devices of the charts always shown first, so that none of them share a colour.
  const coloured = [
    ...new Set(
      [...withPoints]
        .sort((x, y) => Number(x.extra) - Number(y.extra))
        .flatMap((c) => c.lines.map((l) => l.device.id))
    ),
  ]
  const colorOf = (d: DeviceView) =>
    COLORS[coloured.indexOf(d.id) % COLORS.length]
  const main = withPoints.filter((c) => !c.extra || asked.has(c.key))
  const more = withPoints.filter((c) => c.extra && !asked.has(c.key))
  const setpoints = new Set(
    charts.flatMap((c) =>
      c.lines.filter((l) => l.measure.setpoint).map((l) => l.device.id)
    )
  ).size
  const curvesOf = (c: RoomChart<DeviceView>): MeasureCurve[] => [
    ...c.lines.map((l) => ({
      id: `${l.device.id}.${l.measure.field}`,
      label: !l.measure.setpoint
        ? l.device.name
        : setpoints > 1
          ? `${l.measure.label} · ${l.device.name}`
          : l.measure.label,
      unit: l.measure.unit,
      color: colorOf(l.device),
      points: pointsOf(l),
      dashed: l.measure.setpoint,
      step: l.measure.setpoint,
    })),
    ...(c.key === "temperature" && outdoor.length > 0
      ? [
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
      : []),
  ]
  return (
    <>
      <PageHeader
        title={title}
        description={tn(devices.length, "{n} appareil", "{n} appareils")}
        actions={
          <PeriodPicker value={period} periods={periods} onChange={setPeriod} />
        }
      />
      <div className="grid items-start gap-4 lg:grid-cols-2">
        {day.loading && measured.length > 0 ? (
          <Skeleton className="h-72 rounded-3xl" />
        ) : (
          main.map((c) => (
            <Card key={c.key} className="min-w-0 gap-3 rounded-3xl">
              <CardHeader>
                <CardTitle>{c.label}</CardTitle>
              </CardHeader>
              <CardContent className="min-w-0">
                <MeasureChart
                  curves={curvesOf(c)}
                  period={period}
                  now={histories.now}
                  loading={histories.loading}
                  className="h-60"
                />
              </CardContent>
            </Card>
          ))
        )}
        <Card className="min-w-0 gap-2 rounded-3xl">
          <CardHeader>
            <CardTitle>{t("Appareils")}</CardTitle>
          </CardHeader>
          <CardContent>
            {devices.length === 0 ? (
              <p className="py-3 text-sm text-muted-foreground">
                {t("Aucun appareil.")}
              </p>
            ) : (
              devices.map((d) => <DeviceLine key={d.id} d={d} />)
            )}
            {devices.length > 0 && !day.loading && withPoints.length === 0 && (
              <p className="mt-2 flex items-start gap-2.5 rounded-2xl bg-muted/50 px-3.5 py-3 text-sm text-muted-foreground">
                <Info className="mt-0.5 size-4 flex-none" />
                {t(
                  "Aucun appareil de cette pièce ne donne de mesure à tracer."
                )}
              </p>
            )}
          </CardContent>
        </Card>
      </div>
      {more.length > 0 && (
        <div className="mt-4 flex flex-wrap items-center gap-2">
          <span className="text-sm text-muted-foreground">
            {t("Afficher aussi")}
          </span>
          {more.map((c) => (
            <Button
              key={c.key}
              variant="outline"
              size="sm"
              className="rounded-full border-dashed text-muted-foreground"
              onClick={() => setAsked(new Set([...asked, c.key]))}
            >
              <Plus /> {c.label}
            </Button>
          ))}
        </div>
      )}
    </>
  )
}
