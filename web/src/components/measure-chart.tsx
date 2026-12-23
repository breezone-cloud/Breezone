import { useState } from "react"
import { CartesianGrid, ComposedChart, Line, XAxis, YAxis } from "recharts"
import { number, watts } from "@/lib/format"
import { t } from "@/lib/i18n"
import {
  PERIOD_HOURS,
  periodPoint,
  periodTick,
  type HistoryPeriod,
} from "@/lib/periods"
import { cn } from "@/lib/utils"
import {
  ChartContainer,
  ChartTooltip,
  ChartTooltipContent,
  type ChartConfig,
} from "@/components/ui/chart"
import { Skeleton } from "@/components/ui/skeleton"

export type MeasureCurve = {
  /** Its own on the chart: "d12.humidity". */
  id: string
  label: string
  unit: string
  color: string
  points: [number, number][]
  /** What was asked, or the outdoors: beside what is measured. */
  dashed?: boolean
  /** Holds its value until the next one. */
  step?: boolean
  /** Starts hidden: its legend shows it. */
  off?: boolean
}

function show(v: number, unit: string) {
  if (unit === "W") return watts(v)
  const n = number(v, Math.abs(v) < 100 && unit !== "%" ? 1 : 0)
  return unit === "°C" ? `${n}°` : unit ? `${n}\u00a0${unit}` : n
}

/**
 * Curves over a period, an axis on each side for two units. The time goes up to `now`: a curve
 * that stops before shows that its device stopped answering.
 */
export function MeasureChart({
  curves,
  period,
  now,
  loading,
  className,
}: {
  curves: MeasureCurve[]
  period: HistoryPeriod
  /** When the curves were read (seconds). */
  now: number
  loading?: boolean
  className?: string
}) {
  // The curves switched against how they start.
  const [toggled, setToggled] = useState<ReadonlySet<string>>(new Set())
  const drawn = curves.filter((c) => c.points.length > 0)
  const hidden = (c: MeasureCurve) => !!c.off !== toggled.has(c.id)
  const toggle = (id: string) =>
    setToggled((h) => {
      const next = new Set(h)
      if (!next.delete(id)) next.add(id)
      return next
    })
  const rows = new Map<number, Record<string, number>>()
  drawn.forEach((c, i) => {
    for (const [ts, v] of c.points) {
      const row = rows.get(ts) ?? { ts }
      row[`c${i}`] = v
      rows.set(ts, row)
    }
  })
  const data = [...rows.values()].sort((a, b) => a.ts - b.ts)
  const units = [...new Set(drawn.map((c) => c.unit))]
  const config = Object.fromEntries(
    drawn.map((c, i) => [`c${i}`, { label: c.label, color: c.color }])
  ) satisfies ChartConfig
  const height = cn("h-52", className)
  if (loading) return <Skeleton className={cn("w-full", height)} />
  if (data.length < 2)
    return (
      <p
        className={cn(
          "grid h-28 place-items-center text-center text-sm text-muted-foreground"
        )}
      >
        {t(
          "Pas encore assez de relevés : ils s'accumulent toutes les 5 minutes."
        )}
      </p>
    )
  const from = Math.max(data[0].ts, now - PERIOD_HOURS[period] * 3600)
  return (
    <div className="grid min-w-0 gap-2">
      <ChartContainer
        config={config}
        className={cn("aspect-auto w-full", height)}
      >
        <ComposedChart data={data} margin={{ left: 0, right: 4, top: 6 }}>
          <CartesianGrid vertical={false} />
          <XAxis
            dataKey="ts"
            type="number"
            scale="time"
            domain={[from, Math.max(now, data[data.length - 1].ts)]}
            allowDataOverflow
            tickFormatter={(ts: number) => periodTick(period, ts)}
            tickLine={false}
            axisLine={false}
            minTickGap={40}
          />
          {units.map((unit, i) => (
            <YAxis
              key={unit}
              yAxisId={unit}
              orientation={i === 1 ? "right" : "left"}
              hide={i > 1}
              width={unit.length > 2 ? 72 : unit === "W" ? 60 : 48}
              tickLine={false}
              axisLine={false}
              domain={
                unit === "%"
                  ? [0, 100]
                  : unit === "W"
                    ? [
                        (min: number) => Math.min(0, min),
                        (max: number) => Math.max(10, max * 1.1),
                      ]
                    : ["dataMin - 1", "dataMax + 1"]
              }
              tickCount={3}
              tickFormatter={(v: number) => show(Math.round(v), unit)}
            />
          ))}
          <ChartTooltip
            content={
              <ChartTooltipContent
                labelFormatter={(_, p) =>
                  p?.[0] ? periodPoint(period, Number(p[0].payload.ts)) : ""
                }
                formatter={(value, name, item) => {
                  const c = drawn[Number(String(name).slice(1))]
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
                        {show(Number(value), c.unit)}
                      </span>
                    </div>
                  )
                }}
              />
            }
          />
          {drawn.map((c, i) => (
            <Line
              key={c.id}
              yAxisId={c.unit}
              dataKey={`c${i}`}
              type={c.step ? "stepAfter" : "monotone"}
              stroke={`var(--color-c${i})`}
              strokeWidth={c.dashed ? 1.5 : 2}
              strokeDasharray={c.dashed ? "5 4" : undefined}
              dot={false}
              connectNulls
              isAnimationActive={false}
              hide={hidden(c)}
            />
          ))}
        </ComposedChart>
      </ChartContainer>
      <div className="flex flex-wrap gap-1.5">
        {drawn.map((c) => (
          <button
            key={c.id}
            type="button"
            onClick={() => toggle(c.id)}
            aria-pressed={!hidden(c)}
            className={cn(
              "inline-flex items-center gap-1.5 rounded-full border px-2.5 py-1 text-xs transition-opacity",
              hidden(c) && "opacity-40"
            )}
          >
            <span
              className="size-2.5 rounded-sm"
              style={{ background: c.color }}
            />
            {c.label}
            <span className="tabular font-medium">
              {show(c.points[c.points.length - 1][1], c.unit)}
            </span>
          </button>
        ))}
      </div>
    </div>
  )
}
