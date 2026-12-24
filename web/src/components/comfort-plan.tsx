import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { ChevronDown, SlidersHorizontal } from "lucide-react"
import type {
  ComfortCommand,
  ComfortEffect,
  DeviceComfort,
  DeviceView,
  Mode,
} from "@/lib/api"
import { api, currentUser } from "@/lib/api"
import {
  comfortColor,
  comfortDevices,
  isPilotHeater,
  isQuiet,
} from "@/lib/comfort"
import { MODE_LABEL, errorText, formatTemp, time } from "@/lib/format"
import { isMode } from "@/lib/heaters"
import { locale, t } from "@/lib/i18n"
import {
  ofThisServer,
  useChosenInstallation,
} from "@/lib/selected-installation"
import { TEMPO_COLOR, TEMPO_LABEL } from "@/lib/tempo"
import { cn } from "@/lib/utils"
import { HEATER_MODE_LABEL } from "@/components/heaters"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"

export function useComfortProfiles() {
  return useQuery({
    queryKey: ["comfort-profiles"],
    queryFn: api.comfortProfiles,
  })
}

/** What a stretch of a frieze sets, in a few words. */
export function comfortText(
  e: ComfortEffect | null,
  profiles: { id: number; name: string }[]
) {
  if (!e) return ""
  if (e.mode === "comfort")
    return (
      profiles.find((p) => p.id === e.profile_id)?.name ?? t("profil supprimé")
    )
  if (e.on === false) return t("Éteint")
  const mode = isMode(e.to)
    ? HEATER_MODE_LABEL[e.to]
    : e.to && e.to in MODE_LABEL
      ? MODE_LABEL[e.to as Mode]
      : null
  const parts = [mode, e.setpoint === null ? null : formatTemp(e.setpoint)]
  return parts.filter(Boolean).join(" · ") || t("Allumé")
}

/** The colour and the name of each profile. */
export function ComfortLegend({
  profiles,
}: {
  profiles: { id: number; name: string; color: string | null }[]
}) {
  return (
    <div className="flex flex-wrap gap-x-4 gap-y-1 text-xs text-muted-foreground">
      {profiles.map((p) => (
        <span key={p.id} className="inline-flex items-center gap-1.5">
          <span
            className="size-2.5 rounded-[3px] ring-1 ring-border"
            style={{ background: p.color ?? "var(--primary)" }}
          />
          {p.name}
        </span>
      ))}
    </div>
  )
}

export function HourAxis() {
  return (
    <div className="flex justify-between text-[10px] text-muted-foreground">
      {["0 h", "6 h", "12 h", "18 h", "24 h"].map((h) => (
        <span key={h}>{h}</span>
      ))}
    </div>
  )
}

function dayName(day: string, index: number) {
  if (index === 0) return t("Aujourd'hui")
  if (index === 1) return t("Demain")
  const name = new Date(`${day}T12:00:00`).toLocaleDateString(locale(), {
    weekday: "long",
  })
  return name.charAt(0).toUpperCase() + name.slice(1)
}

/** One day of what the automations plan, from midnight to midnight. */
function DayStrip({
  day,
  index,
  now,
  view,
}: {
  day: DeviceComfort["days"][number]
  index: number
  now: number
  view: DeviceComfort
}) {
  const first = day.segments[0]?.start ?? 0
  const last = day.segments[day.segments.length - 1]?.end ?? first + 86_400
  const span = Math.max(1, last - first)
  return (
    <>
      <span className="flex items-center gap-1.5 text-xs text-muted-foreground">
        {dayName(day.day, index)}
        {day.color && (
          <span
            className="size-2 rounded-full ring-1 ring-border"
            style={{ background: TEMPO_COLOR[day.color] }}
            title={TEMPO_LABEL[day.color]}
          />
        )}
      </span>
      <div className="relative flex h-5 overflow-hidden rounded-md border border-dashed bg-background">
        {day.segments.map((s) => {
          const words = comfortText(s.effect, view.profiles)
          return (
            <div
              key={s.start}
              className={cn(
                "flex items-center justify-center overflow-hidden text-[10px] font-medium whitespace-nowrap",
                isQuiet(s.effect)
                  ? "text-muted-foreground"
                  : "text-primary-foreground"
              )}
              style={{
                width: `${((s.end - s.start) / span) * 100}%`,
                background: comfortColor(s.effect, view.profiles),
              }}
              title={`${time(s.start)} → ${time(s.end)}${words ? ` · ${words}` : ""}`}
            >
              {s.end - s.start >= 3 * 3600 ? words : null}
            </div>
          )
        })}
        {now > first && now < last && (
          <span
            className="absolute inset-y-0 w-0.5 bg-foreground"
            style={{ left: `${((now - first) / span) * 100}%` }}
          />
        )}
      </div>
    </>
  )
}

/** What the automations plan for a zone, an air conditioner or a heater (read only). */
export function ComfortPlanCard({ device }: { device: DeviceView }) {
  const all = useQuery({ queryKey: ["status"], queryFn: api.status }).data ?? []
  const ours = ofThisServer(device, all)
  const plan = useQuery({
    queryKey: ["device-comfort", device.id],
    queryFn: () => api.deviceComfort(device.id),
    refetchInterval: 60_000,
    enabled: ours,
  })
  const admin = currentUser()?.role === "admin"
  const view = plan.data
  if (!ours || !view) return null
  const now = plan.dataUpdatedAt / 1000
  const current = view.days[0]?.segments.find(
    (s) => s.start <= now && now < s.end && s.effect
  )
  const rule = view.automations.find((a) => a.id === current?.automation_id)
  const what = comfortText(current?.effect ?? null, view.profiles)
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <div className="flex flex-wrap items-start justify-between gap-2">
          <CardTitle>{t("Ce que prévoient les automatismes")}</CardTitle>
          {admin && (
            <Link
              to="/climatisation/profils"
              className="text-sm font-medium text-primary hover:underline"
            >
              {t("Profils ›")}
            </Link>
          )}
        </div>
        <CardDescription>
          {what && rule
            ? t("Prévu maintenant : « {what} », par {rule}", {
                what,
                rule: rule.name,
              })
            : what
              ? t("Prévu maintenant : « {what} »", { what })
              : view.automations.length
                ? t("Rien de prévu à cette heure.")
                : isPilotHeater(device)
                  ? t("Aucun automatisme ne pilote ce radiateur.")
                  : t("Aucun automatisme ne pilote cette zone.")}
        </CardDescription>
      </CardHeader>
      {(view.own_schedule || view.days.length > 0) && (
        <CardContent className="grid gap-4">
          {view.own_schedule && (
            <div className="rounded-2xl bg-muted/60 px-3 py-2.5 text-sm">
              <div className="font-medium">
                {t("Le planning du radiateur décide des heures de chauffe")}
              </div>
              <div className="text-xs text-muted-foreground">
                {t(
                  "Il est réglé dans l'application du fabricant. Les profils de confort laissent ce radiateur tranquille tant qu'il est en mode Programme."
                )}
              </div>
            </div>
          )}
          {view.days.length > 0 && (
            <div
              className={cn("grid gap-3", view.own_schedule && "opacity-40")}
            >
              <div className="grid grid-cols-[88px_minmax(0,1fr)] items-center gap-x-3 gap-y-2">
                {view.days.map((d, i) => (
                  <DayStrip
                    key={d.day}
                    day={d}
                    index={i}
                    now={now}
                    view={view}
                  />
                ))}
                <span />
                <HourAxis />
              </div>
              <ComfortLegend profiles={view.profiles} />
              <p className="text-xs text-muted-foreground">
                {t(
                  "Un réglage fait à la main tient jusqu'au prochain automatisme. Ce qui est éteint le reste."
                )}
              </p>
            </div>
          )}
        </CardContent>
      )}
    </Card>
  )
}

/** « Profil » in the header of Confort thermique: a profile for the whole home, by hand. */
export function ComfortMenu() {
  const qc = useQueryClient()
  const profiles = useComfortProfiles().data
  const all = useQuery({ queryKey: ["status"], queryFn: api.status }).data ?? []
  const devices =
    useQuery({ queryKey: ["devices"], queryFn: api.devices }).data ?? []
  const chosen = useChosenInstallation()
  const admin = currentUser()?.role === "admin"
  const apply = useMutation({
    mutationFn: (c: ComfortCommand) => api.applyComfort(c),
    onSuccess: ({ results }) => {
      const failed = results.filter((r) => !r.ok).length
      if (failed) toast.warning(t("{n} appareil(s) en échec", { n: failed }))
      else if (results.length === 0)
        toast.info(t("Rien à régler : ce qui est éteint le reste."))
      else toast.success(t("Profil appliqué"))
      qc.invalidateQueries({ queryKey: ["status"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["shedding"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const drives = comfortDevices(devices, all).some((d) => d.can_control)
  if (!profiles || !drives || chosen?.access === "node") return null
  if (profiles.length === 0)
    return admin ? (
      <Button variant="outline" size="sm" asChild>
        <Link to="/climatisation/profils">
          <SlidersHorizontal /> {t("Profils de confort")}
        </Link>
      </Button>
    ) : null
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <Button variant="outline" size="sm" disabled={apply.isPending}>
          <SlidersHorizontal /> {t("Profil")} <ChevronDown />
        </Button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        {profiles.map((p) => (
          <DropdownMenuItem
            key={p.id}
            onSelect={() => apply.mutate({ profile_id: p.id, room_id: null })}
          >
            <span
              className="size-2.5 rounded-full"
              style={{ background: p.color ?? "var(--primary)" }}
            />
            {p.name}
          </DropdownMenuItem>
        ))}
        <DropdownMenuSeparator />
        <DropdownMenuItem
          onSelect={() => apply.mutate({ profile_id: null, room_id: null })}
        >
          {t("Celui prévu à cette heure")}
        </DropdownMenuItem>
        {admin && (
          <DropdownMenuItem asChild>
            <Link to="/climatisation/profils">{t("Gérer les profils")}</Link>
          </DropdownMenuItem>
        )}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
