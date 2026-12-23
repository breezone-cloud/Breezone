import { useEffect, useState } from "react"
import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import {
  AppWindow,
  CalendarClock,
  ChevronRight,
  Droplet,
  Flame,
  Moon,
  Power,
  Snowflake,
  ZapOff,
  type LucideIcon,
} from "lucide-react"
import { api, type DeviceView } from "@/lib/api"
import {
  commonModes,
  heaterModes,
  isMode,
  modeWhenOn,
  roomReadings,
  sharedMode,
  temperatureReader,
  type HeaterMode,
  type HeaterRoom,
} from "@/lib/heaters"
import { roomHold, useHolds } from "@/lib/shedding"
import { errorText, formatTemp } from "@/lib/format"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Sparkline } from "@/components/sparkline"
import { FitText } from "@/components/fit-text"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip"

/** The modes of the cards and of « Tous »; Confort -1 and -2 are on the page of the room. */
export const MAIN_HEATER_MODES: HeaterMode[] = [
  "schedule",
  "comfort",
  "eco",
  "frost",
  "off",
]

export const HEATER_MODE_LABEL: Record<HeaterMode, string> = {
  schedule: t("Programme"),
  comfort: t("Confort"),
  comfort_1: t("Confort -1"),
  comfort_2: t("Confort -2"),
  eco: t("Éco"),
  frost: t("Hors-gel"),
  off: t("Arrêt"),
}

export const HEATER_MODE_ICON: Record<HeaterMode, LucideIcon> = {
  schedule: CalendarClock,
  comfort: Flame,
  comfort_1: Flame,
  comfort_2: Flame,
  eco: Moon,
  frost: Snowflake,
  off: Power,
}

/** Colors of each mode: the tones of the zones (heat, fan purple for eco, cool for frost). */
export const HEATER_MODE_TONE: Record<
  HeaterMode,
  { text: string; bg: string; ring: string; color: string }
> = {
  schedule: {
    text: "text-primary",
    bg: "bg-primary/15",
    ring: "ring-primary/40",
    color: "var(--primary)",
  },
  comfort: {
    text: "text-heat",
    bg: "bg-heat/15",
    ring: "ring-heat/40",
    color: "var(--heat)",
  },
  comfort_1: {
    text: "text-heat",
    bg: "bg-heat/15",
    ring: "ring-heat/40",
    color: "var(--heat)",
  },
  comfort_2: {
    text: "text-heat",
    bg: "bg-heat/15",
    ring: "ring-heat/40",
    color: "var(--heat)",
  },
  eco: {
    text: "text-fan",
    bg: "bg-fan/15",
    ring: "ring-fan/40",
    color: "var(--fan)",
  },
  frost: {
    text: "text-cool",
    bg: "bg-cool/15",
    ring: "ring-cool/40",
    color: "var(--cool)",
  },
  off: {
    text: "text-muted-foreground",
    bg: "bg-muted",
    ring: "ring-border",
    color: "var(--muted-foreground)",
  },
}

/** Sets a mode on several heaters: those that do not take it keep theirs. */
export function useHeaterModes() {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: async ({
      heaters,
      mode,
    }: {
      heaters: DeviceView[]
      mode: HeaterMode
    }) => {
      const targets = heaters.filter(
        (d) => d.can_control && heaterModes(d).includes(mode)
      )
      await Promise.all(
        targets.map((d) => api.act(d.id, "climate.heater", "set", { mode }))
      )
    },
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["devices"] })
      // A heater held keeps the mode chosen for later.
      qc.invalidateQueries({ queryKey: ["shedding"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
}

/** The modes as icons with their name in a tooltip, as the modes of an Airzone system. */
export function HeaterModeToggle({
  value,
  modes = MAIN_HEATER_MODES,
  allowed,
  disabled,
  onChange,
  label,
  className,
  compact,
}: {
  value: HeaterMode | null
  modes?: HeaterMode[]
  /** The modes that can be chosen; the others are shown greyed. */
  allowed: HeaterMode[]
  disabled?: boolean
  onChange: (m: HeaterMode) => void
  label: string
  className?: string
  /** Smaller buttons, to sit beside the temperature of a card. */
  compact?: boolean
}) {
  return (
    <ToggleGroup
      type="single"
      value={value ?? ""}
      onValueChange={(v) => isMode(v) && v !== value && onChange(v)}
      aria-label={label}
      className={cn(
        "rounded-2xl border bg-card/60 p-1",
        compact && "gap-1",
        className
      )}
    >
      {modes.map((m) => {
        const Icon = HEATER_MODE_ICON[m]
        return (
          <Tooltip key={m}>
            <TooltipTrigger asChild>
              <ToggleGroupItem
                value={m}
                aria-label={HEATER_MODE_LABEL[m]}
                disabled={disabled || !allowed.includes(m)}
                className={cn(
                  "rounded-xl",
                  compact && "size-8 min-w-8 px-0",
                  value === m && HEATER_MODE_TONE[m].text
                )}
              >
                <Icon />
              </ToggleGroupItem>
            </TooltipTrigger>
            <TooltipContent>{HEATER_MODE_LABEL[m]}</TooltipContent>
          </Tooltip>
        )
      })}
    </ToggleGroup>
  )
}

/** The state of the heaters of a room: their mode in its color, « Modes différents » otherwise. */
export function HeaterStatus({ heaters }: { heaters: DeviceView[] }) {
  if (heaters.every((d) => !d.available))
    return <span>{t("indisponible")}</span>
  const mode = sharedMode(heaters)
  if (!mode) return <span>{t("Modes différents")}</span>
  if (mode === "off") return <span>{HEATER_MODE_LABEL.off}</span>
  const Icon = HEATER_MODE_ICON[mode]
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 font-medium",
        HEATER_MODE_TONE[mode].text
      )}
    >
      <Icon className="size-3.5" />
      {HEATER_MODE_LABEL[mode]}
    </span>
  )
}

/** The page of the room of a heater (`/climatisation/radiateurs/r12`). */
export const heaterRoomPath = (key: string) =>
  `/climatisation/radiateurs/${key}`

/** The mode the heaters of each card had when switched off here, to take it back. */
const lastModes = new Map<string, HeaterMode>()

/** A room heated by electric heaters: the card of a zone, its modes in place of the setpoint. */
export function HeaterRoomCard({
  room,
  devices,
  curve = false,
}: {
  room: HeaterRoom
  /** Every device of the page: the sensors of the room give its humidity. */
  devices: DeviceView[]
  /** Shows the temperature of the last 24 h, as the zones of a group do. */
  curve?: boolean
}) {
  const setModes = useHeaterModes()
  const mode = sharedMode(room.heaters)
  // By heaters: one of them alone and its whole room are two cards.
  const cardKey = room.heaters.map((d) => d.id).join(",")
  const tone = mode && mode !== "off" ? HEATER_MODE_TONE[mode] : null
  // Held (load shedding, an open window): the colour says what it does, the toggle what was chosen.
  const hold = roomHold(room.heaters, useHolds())
  const { temp, humidity } = roomReadings(room, devices)
  const allowed = commonModes(room.heaters)
  const chosen = hold ? hold.chosen : mode
  const on = chosen !== "off"
  const canDrive = room.heaters.some((d) => d.can_control && d.available)
  const reader = temperatureReader(room, devices)
  const history = useQuery({
    queryKey: ["device-history", reader?.device.id, 24],
    queryFn: () => api.deviceHistory(reader?.device.id ?? 0, 24, 96),
    enabled: curve && !!reader,
    refetchInterval: 5 * 60_000,
  })
  const trend =
    curve && reader ? (history.data?.series[reader.field] ?? []) : []

  return (
    <div
      className={cn(
        "group @container relative flex h-full flex-col overflow-hidden rounded-3xl border bg-card p-5 transition-all",
        tone && "shadow-xl ring-1",
        tone?.ring
      )}
    >
      {tone && (
        <div
          className={cn(
            "pointer-events-none absolute -top-16 -right-16 size-48 rounded-full blur-3xl",
            tone.bg
          )}
        />
      )}
      <div className="relative flex items-start justify-between gap-3">
        <div className="min-w-0 flex-1">
          <Link to={heaterRoomPath(room.key)} className="block">
            <div className="flex items-center gap-1.5">
              <FitText as="h3" className="text-base font-semibold">
                {room.name}
              </FitText>
              <ChevronRight className="size-4 shrink-0 text-muted-foreground transition-transform group-hover:translate-x-0.5" />
            </div>
            <div className="mt-0.5 flex items-center gap-1.5 text-xs text-muted-foreground">
              <HeaterStatus heaters={room.heaters} />
            </div>
          </Link>
          {hold && (
            <HoldFlag reason={hold.reason} mode={mode} className="mt-1.5" />
          )}
        </div>
        {allowed.includes("off") && (
          <Switch
            checked={on}
            disabled={!canDrive || setModes.isPending}
            onCheckedChange={(v) => {
              if (!v && chosen) lastModes.set(cardKey, chosen)
              const next = v
                ? modeWhenOn(allowed, lastModes.get(cardKey))
                : "off"
              if (next) setModes.mutate({ heaters: room.heaters, mode: next })
            }}
            aria-label={on ? t("Éteindre") : t("Allumer")}
          />
        )}
      </div>

      {trend.length > 1 && (
        <Sparkline
          points={trend}
          format={(v) => formatTemp(v)}
          className={cn(
            "relative mt-4 h-9 w-full",
            tone ? tone.text : "text-muted-foreground/70"
          )}
          label={t("Température sur 24 h : de {min} à {max}", {
            min: formatTemp(Math.min(...trend.map((p) => p[1]))),
            max: formatTemp(Math.max(...trend.map((p) => p[1]))),
          })}
        />
      )}

      <div
        className={cn(
          "relative mt-auto flex flex-wrap items-end justify-between gap-2",
          trend.length > 1 ? "pt-3" : "pt-5"
        )}
      >
        <div>
          <div className="tabular text-4xl leading-none font-semibold tracking-tight @3xs:text-5xl">
            {formatTemp(temp)}
          </div>
          {humidity !== null && (
            <div className="mt-2 inline-flex items-center gap-1 text-sm text-muted-foreground">
              <Droplet className="size-3.5" /> {Math.round(humidity)} %
            </div>
          )}
        </div>
        <HeaterModeToggle
          value={chosen}
          // Off is the switch, as on the card of a zone.
          modes={MAIN_HEATER_MODES.filter((m) => m !== "off")}
          allowed={allowed}
          disabled={!canDrive || setModes.isPending}
          onChange={(m) => setModes.mutate({ heaters: room.heaters, mode: m })}
          label={t("Mode de {name}", { name: room.name })}
          className={cn("ml-auto border-0 bg-muted/60", !on && "opacity-60")}
          compact
        />
      </div>
    </div>
  )
}

/** « Délesté · Éco », « Fenêtre ouverte · Hors-gel »: why a room is held. */
export function HoldFlag({
  reason,
  mode,
  since,
  className,
}: {
  reason: "shed" | "window"
  mode?: HeaterMode | null
  /** The window has been open since then. */
  since?: number
  className?: string
}) {
  const Icon = reason === "shed" ? ZapOff : AppWindow
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    if (!since) return
    const timer = setInterval(() => setNow(Date.now()), 30_000)
    return () => clearInterval(timer)
  }, [since])
  const label =
    reason === "shed"
      ? t("Délesté")
      : since
        ? t("Fenêtre ouverte depuis {n} min", {
            n: Math.max(1, Math.round((now / 1000 - since) / 60)),
          })
        : t("Fenêtre ouverte")
  return (
    <span
      className={cn(
        "inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-medium",
        reason === "shed"
          ? "bg-warning/15 text-warning"
          : "bg-cool/15 text-cool",
        className
      )}
    >
      <Icon className="size-3" />
      {mode ? `${label} · ${HEATER_MODE_LABEL[mode]}` : label}
    </span>
  )
}
