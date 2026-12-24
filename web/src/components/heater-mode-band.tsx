import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip"
import { HEATER_MODE_LABEL, HEATER_MODE_TONE } from "@/components/heaters"
import type { ModePeriod } from "@/lib/api"
import { dateTime } from "@/lib/format"
import { HEATER_MODES, modeSpans, type HeaterMode } from "@/lib/heaters"
import { t } from "@/lib/i18n"

/** Confort -1 and -2 share the colour of Confort: paler and paler. */
const OPACITY: Partial<Record<HeaterMode, number>> = {
  comfort_1: 0.65,
  comfort_2: 0.4,
  off: 0.35,
}

const paint = (mode: HeaterMode) => ({
  background: HEATER_MODE_TONE[mode].color,
  opacity: OPACITY[mode],
})

/** Under the curve of a room, the modes its heaters were in: a band each, on the same time axis. */
export function HeaterModeBand({
  heaters,
  from,
  until,
}: {
  heaters: { id: number; name: string; modes: ModePeriod[] }[]
  from: number
  until: number
}) {
  const bands = heaters
    .map((h) => ({ ...h, spans: modeSpans(h.modes, from, until) }))
    .filter((h) => h.spans.length > 0)
  if (bands.length === 0) return null
  const seen = HEATER_MODES.filter((m) =>
    bands.some((b) => b.spans.some((s) => s.mode === m))
  )
  return (
    <div className="mt-3 space-y-2">
      {bands.map((b) => (
        // The margins of the plot above: its axis on the left, 8 px on the right.
        <div key={b.id} className="pr-2 pl-9">
          {heaters.length > 1 && (
            <div className="mb-1 truncate text-xs text-muted-foreground">
              {b.name}
            </div>
          )}
          <div
            role="group"
            aria-label={t("Modes de {name}", { name: b.name })}
            className="relative h-3 overflow-hidden rounded-full bg-muted/50"
          >
            {b.spans.map((s) => (
              <Tooltip key={s.since}>
                <TooltipTrigger asChild>
                  <span
                    className="absolute inset-y-0"
                    style={{
                      left: `${s.left}%`,
                      width: `${s.width}%`,
                      ...paint(s.mode),
                    }}
                  />
                </TooltipTrigger>
                <TooltipContent>
                  {HEATER_MODE_LABEL[s.mode]} · {dateTime(s.since)} –{" "}
                  {dateTime(s.until)}
                </TooltipContent>
              </Tooltip>
            ))}
          </div>
        </div>
      ))}
      <div className="flex flex-wrap justify-center gap-x-4 gap-y-1 text-xs text-muted-foreground">
        {seen.map((m) => (
          <span key={m} className="inline-flex items-center gap-1.5">
            <span className="size-2.5 rounded-sm" style={paint(m)} />
            {HEATER_MODE_LABEL[m]}
          </span>
        ))}
      </div>
    </div>
  )
}
