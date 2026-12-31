import { useEffect, useState } from "react"
import { useMutation, useQueries, useQueryClient } from "@tanstack/react-query"
import { RefreshCw } from "lucide-react"
import {
  CartesianGrid,
  ComposedChart,
  Line,
  ReferenceArea,
  XAxis,
  YAxis,
} from "recharts"
import { toast } from "sonner"
import { api } from "@/lib/api"
import type { DeviceView } from "@/lib/api"
import { dateTime, errorText, number, time } from "@/lib/format"
import { locale, t } from "@/lib/i18n"
import { internetDevices, outages } from "@/lib/internet"
import { sensorText } from "@/lib/sensors"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
} from "@/components/ui/chart"
import type { ChartConfig } from "@/components/ui/chart"
import { useOverview } from "./context"

/** A measure takes about 15 s; one that gives the same speeds again is not waited for longer. */
const MEASURE_MS = 45_000

type CurveKey = "download" | "upload" | "response"

/** The speeds on the left axis, held from one measure to the next; the response time on the right. */
const CURVES: {
  key: CurveKey
  label: string
  unit: string
  color: string
}[] = [
  {
    key: "download",
    label: t("Débit descendant"),
    unit: "Mbit/s",
    color: "var(--chart-1)",
  },
  {
    key: "upload",
    label: t("Débit montant"),
    unit: "Mbit/s",
    color: "var(--chart-2)",
  },
  {
    key: "response",
    label: t("Temps de réponse"),
    unit: "ms",
    color: "var(--warning)",
  },
]

const config = Object.fromEntries(
  CURVES.map((c) => [c.key, { label: c.label, color: c.color }])
) satisfies ChartConfig

/** Measures the speed now, turning until the new speeds are there. */
function MeasureButton({
  device,
  speeds,
}: {
  device: DeviceView
  /** The speeds shown: they change once the measure is done. */
  speeds: string
}) {
  const qc = useQueryClient()
  const [before, setBefore] = useState<string | null>(null)
  const press = useMutation({
    mutationFn: () => api.act(device.id, "generic.button", "press", {}),
    onMutate: () => setBefore(speeds),
    onError: (e) => {
      setBefore(null)
      toast.error(errorText(e))
    },
  })
  const measuring = before === speeds
  useEffect(() => {
    if (!measuring) return
    const timer = setTimeout(() => setBefore(null), MEASURE_MS)
    return () => {
      clearTimeout(timer)
      setBefore(null)
      qc.invalidateQueries({ queryKey: ["device-history"] })
    }
  }, [measuring, qc])
  return (
    <Button
      size="icon-xs"
      variant="ghost"
      className="text-muted-foreground"
      aria-label={t("Mesurer le débit")}
      title={t("Mesurer le débit")}
      disabled={!device.available || measuring}
      onClick={() => press.mutate()}
    >
      <RefreshCw className={cn(measuring && "animate-spin")} />
    </Button>
  )
}

/** The Internet connection: what it is now, and its speeds, response time and outages on one chart. */
export function InternetBlock({ hours }: { hours: number }) {
  const { devices } = useOverview()
  const [hidden, setHidden] = useState<ReadonlySet<CurveKey>>(new Set())
  const line = internetDevices(devices)
  const [download, upload, response, online] = useQueries({
    queries: [line?.download, line?.upload, line?.response, line?.online].map(
      (d) => ({
        queryKey: ["device-history", d?.id, hours],
        queryFn: () =>
          api.deviceHistory(d?.id ?? 0, hours, hours > 24 ? 168 : 96),
        enabled: d !== undefined,
        refetchInterval: 5 * 60_000,
      })
    ),
  })
  const histories = { download, upload, response }
  const rows = new Map<number, Record<string, number>>()
  const row = (ts: number) => {
    const r = rows.get(ts) ?? { ts }
    rows.set(ts, r)
    return r
  }
  for (const c of CURVES)
    for (const [ts, v] of histories[c.key].data?.series.value ?? [])
      row(ts)[c.key] = v
  // Down all along, nothing else is measured: the outage still has its place on the axis.
  const up = online.data?.series.code ?? []
  for (const [ts] of up) row(ts)
  const cuts = outages(up, online.data?.bucket ?? 0)
  for (const cut of cuts) row(cut.until)
  const data = [...rows.values()].sort((a, b) => a.ts - b.ts)
  const loading = [download, upload, response, online].some((h) => h.isLoading)
  const toggle = (key: CurveKey) =>
    setHidden((h) => {
      const next = new Set(h)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      return next
    })
  const now = (d: { available: boolean; state: unknown } | undefined) =>
    (d?.available && sensorText((d.state ?? {}) as Record<string, unknown>)) ||
    "–"
  const down =
    !!line?.online?.available &&
    (line.online.state as { code?: string } | null)?.code === "no"

  return (
    <Card className="h-full rounded-3xl">
      <CardContent className="flex flex-col gap-3">
        <div className="flex items-center justify-between gap-3">
          <h3 className="truncate font-heading text-lg font-semibold">
            {t("Connexion internet")}
          </h3>
          <span className="flex shrink-0 items-center gap-1 text-xs text-muted-foreground">
            {hours > 24 ? t("7 derniers jours") : t("24 dernières heures")}
            {line?.measure?.can_control && (
              <MeasureButton
                device={line.measure}
                speeds={JSON.stringify([
                  line.download?.state,
                  line.upload?.state,
                ])}
              />
            )}
          </span>
        </div>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
          <div className="grid content-start gap-0.5 px-2 py-1">
            <span className="text-xs text-muted-foreground">
              {t("Internet accessible")}
            </span>
            <span
              className={cn(
                "tabular font-heading text-lg font-semibold",
                down && "text-destructive"
              )}
            >
              {now(line?.online)}
            </span>
          </div>
          {CURVES.map((c) => (
            <button
              key={c.key}
              type="button"
              onClick={() => toggle(c.key)}
              aria-pressed={!hidden.has(c.key)}
              className={cn(
                "grid content-start gap-0.5 rounded-xl px-2 py-1 text-left transition-opacity hover:bg-accent/40",
                hidden.has(c.key) && "opacity-40"
              )}
            >
              <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
                <span
                  className="size-2.5 shrink-0 rounded-sm"
                  style={{ background: c.color }}
                />
                {c.label}
              </span>
              <span className="tabular font-heading text-lg font-semibold">
                {now(line?.[c.key])}
              </span>
            </button>
          ))}
        </div>
        {data.length > 1 ? (
          <div>
            <div className="flex justify-between px-1 text-xs text-muted-foreground">
              <span>Mbit/s</span>
              <span>ms</span>
            </div>
            <ChartContainer config={config} className="aspect-auto h-48 w-full">
              <ComposedChart data={data} margin={{ left: 0, right: 0, top: 4 }}>
                <CartesianGrid vertical={false} />
                <XAxis
                  dataKey="ts"
                  type="number"
                  scale="time"
                  domain={["dataMin", "dataMax"]}
                  tickFormatter={(ts: number) =>
                    hours > 24
                      ? new Date(ts * 1000).toLocaleDateString(locale(), {
                          weekday: "short",
                        })
                      : time(ts)
                  }
                  tickLine={false}
                  axisLine={false}
                  minTickGap={40}
                />
                {(["Mbit/s", "ms"] as const).map((unit) => (
                  <YAxis
                    key={unit}
                    yAxisId={unit}
                    orientation={unit === "ms" ? "right" : "left"}
                    width={36}
                    tickLine={false}
                    axisLine={false}
                    domain={[0, "auto"]}
                    tickCount={4}
                    tickFormatter={(v: number) => number(v, 0)}
                  />
                ))}
                {cuts.map((cut) => (
                  <ReferenceArea
                    key={cut.from}
                    yAxisId="ms"
                    x1={cut.from}
                    x2={cut.until}
                    fill="var(--destructive)"
                    fillOpacity={0.25}
                  />
                ))}
                <ChartTooltip
                  content={
                    <ChartTooltipContent
                      labelFormatter={(_, p) =>
                        p?.[0] ? dateTime(Number(p[0].payload.ts)) : ""
                      }
                      formatter={(value, name, item) => {
                        const c = CURVES.find((x) => x.key === name)
                        if (!c) return null
                        return (
                          <div className="flex w-full items-center justify-between gap-4">
                            <span className="flex items-center gap-1.5 text-muted-foreground">
                              <span
                                className="size-2 rounded-[2px]"
                                style={{ background: item.color }}
                              />
                              {c.label}
                            </span>
                            <span className="tabular font-medium">
                              {`${number(Number(value), 1)} ${c.unit}`}
                            </span>
                          </div>
                        )
                      }}
                    />
                  }
                />
                {CURVES.map((c) => (
                  <Line
                    key={c.key}
                    yAxisId={c.unit}
                    dataKey={c.key}
                    type={c.key === "response" ? "monotone" : "stepAfter"}
                    stroke={`var(--color-${c.key})`}
                    strokeWidth={2}
                    dot={false}
                    connectNulls={c.key !== "response"}
                    isAnimationActive={false}
                    hide={hidden.has(c.key)}
                  />
                ))}
              </ComposedChart>
            </ChartContainer>
          </div>
        ) : (
          <p className="grid h-48 place-items-center text-sm text-muted-foreground">
            {loading ? "…" : t("Pas encore d'historique.")}
          </p>
        )}
        {cuts.length > 0 && (
          <span className="flex items-center gap-1.5 px-2 text-xs text-muted-foreground">
            <span className="size-2.5 rounded-sm bg-destructive/40" />
            {t("Coupure")}
          </span>
        )}
      </CardContent>
    </Card>
  )
}
