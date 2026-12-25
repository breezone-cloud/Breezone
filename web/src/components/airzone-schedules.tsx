import { useState } from "react"
import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { ArrowRight, Copy, Loader2, RefreshCw, Undo2 } from "lucide-react"
import { toast } from "sonner"
import type {
  AirzoneCopies,
  AirzoneScheduleCopy,
  Installation,
  ZoneCommand,
} from "@/lib/api"
import { api } from "@/lib/api"
import { DAY_LABEL, errorText, MODE_LABEL, relativeTime } from "@/lib/format"
import { t } from "@/lib/i18n"
import { Confirm } from "@/components/confirm"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Checkbox } from "@/components/ui/checkbox"
import { Skeleton } from "@/components/ui/skeleton"
import { Switch } from "@/components/ui/switch"

export function daysText(days: number[], time: string | null) {
  const d = [...days].sort()
  let text: string
  if (d.length === 7) text = t("Tous les jours")
  else if (d.join() === "1,2,3,4,5") text = t("En semaine")
  else if (d.join() === "6,7") text = t("Le week-end")
  else text = d.map((x) => DAY_LABEL[x - 1].slice(0, 3)).join(", ")
  return time ? t("{days} à {time}", { days: text, time }) : text
}

function actionText(a: ZoneCommand) {
  if (a.on === false) return t("Éteindre")
  const parts: string[] = []
  if (a.mode) parts.push(MODE_LABEL[a.mode])
  else if (a.on) parts.push(t("Allumer"))
  if (a.setpoint !== undefined && a.setpoint !== null)
    parts.push(`${a.setpoint}°`)
  return parts.join(" · ") || "—"
}

/** "En semaine à 07:00 → 09:00 · Chaud · 21° · Salon, Bureau". */
function scheduleText(s: AirzoneScheduleCopy, inst: Installation | undefined) {
  const zones = s.zones.map(
    (z) =>
      inst?.zones.find(
        (x) => x.system_id === z.system_id && x.zone_id === z.zone_id
      )?.name ?? t("Zone {id}", { id: z.zone_id })
  )
  return [
    (s.time ? daysText(s.days, s.time) : t("Par dates")) +
      (s.end ? ` → ${s.end.time}` : ""),
    actionText(s.action),
    zones.join(", "),
  ].join(" · ")
}

/** Switches a schedule on or off in Airzone, waiting until it is read back from there. */
function EnabledSwitch({
  schedule: s,
  disabled,
}: {
  schedule: AirzoneScheduleCopy
  disabled: boolean
}) {
  const qc = useQueryClient()
  const change = useMutation({
    mutationFn: (enabled: boolean) =>
      api.setAirzoneScheduleEnabled(s.cloud_id, s.id, enabled),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["agenda"] })
      return qc.invalidateQueries({ queryKey: ["airzone-copies"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Switch
      aria-label={t("Activer « {name} »", { name: s.name })}
      checked={change.isPending ? change.variables : s.enabled}
      loading={change.isPending}
      disabled={disabled}
      onCheckedChange={(v) => change.mutate(v)}
    />
  )
}

/** The schedules of the Airzone app: copied into automations, and switched off in Airzone. */
export function AirzoneCopyCard() {
  const qc = useQueryClient()
  const data = useQuery({
    queryKey: ["airzone-copies"],
    queryFn: api.airzoneCopies,
  })
  const status = useQuery({ queryKey: ["status"], queryFn: api.status })
  // Those to copy. None at first: ticked for those that run, it looked like an on/off switch.
  const [chosen, setChosen] = useState<Record<string, boolean>>({})
  const done = (r: AirzoneCopies) => {
    qc.setQueryData(["airzone-copies"], r)
    for (const key of ["automations", "agenda", "device-comfort"])
      qc.invalidateQueries({ queryKey: [key] })
    for (const f of r.failed ?? []) toast.error(`${f.name} : ${f.error}`)
  }
  const refresh = useMutation({
    mutationFn: api.syncAirzoneSchedules,
    onSuccess: () => qc.invalidateQueries({ queryKey: ["airzone-copies"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const copy = useMutation({
    mutationFn: api.copyAirzoneSchedules,
    onSuccess: (r, keys) => {
      done(r)
      const n = keys.length - (r.failed?.length ?? 0)
      if (n > 0)
        toast.success(
          t("{n} programmation(s) recopiée(s) et désactivée(s) chez Airzone", {
            n,
          })
        )
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const restore = useMutation({
    mutationFn: api.restoreAirzoneSchedules,
    onSuccess: (r) => {
      done(r)
      if (!r.failed?.length) toast.success(t("Rendue à Airzone"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const busy = copy.isPending || restore.isPending
  const view = data.data
  const left = (view?.schedules ?? []).filter((s) => s.copies.length === 0)
  const copied = (view?.schedules ?? []).filter((s) => s.copies.length > 0)
  const isChosen = (s: AirzoneScheduleCopy) => !s.blocked && !!chosen[s.key]
  const keys = left.filter(isChosen).map((s) => s.key)
  const several = new Set(view?.schedules.map((s) => s.installation)).size > 1
  const text = (s: AirzoneScheduleCopy) =>
    scheduleText(
      s,
      status.data?.find((i) => i.id === s.installation_id)
    ) + (several ? ` · ${s.installation}` : "")
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <div className="flex flex-wrap items-start justify-between gap-3">
          <div className="max-w-prose">
            <CardTitle>
              {t("Programmations de l'application Airzone")}
            </CardTitle>
            <CardDescription>
              {t(
                "L'interrupteur active ou désactive une programmation chez Airzone. Cochez celles à recopier en automatismes : elles sont alors désactivées chez Airzone, pour ne pas s'exécuter deux fois."
              )}
            </CardDescription>
          </div>
          {view?.account && (
            <Button
              variant="outline"
              size="sm"
              onClick={() => refresh.mutate()}
              disabled={refresh.isPending}
            >
              <RefreshCw className={refresh.isPending ? "animate-spin" : ""} />{" "}
              {t("Actualiser")}
            </Button>
          )}
        </div>
        {view?.last_error && (
          <p className="text-sm text-destructive">{view.last_error}</p>
        )}
      </CardHeader>
      <CardContent className="grid gap-5">
        {data.isError ? (
          <p className="text-sm text-destructive">{errorText(data.error)}</p>
        ) : !view ? (
          <Skeleton className="h-24 rounded-2xl" />
        ) : !view.account && view.schedules.length === 0 ? (
          <p className="text-sm text-muted-foreground">
            {t(
              "Connectez votre compte Airzone (onglet « Compte Airzone ») pour lire ses programmations."
            )}
          </p>
        ) : view.schedules.length === 0 ? (
          <p className="text-sm text-muted-foreground">
            {t("Aucune programmation dans l'application Airzone.")}
          </p>
        ) : (
          <>
            {left.length > 0 && (
              <div className="grid gap-2">
                {left.map((s) => (
                  <div
                    key={s.key}
                    className="flex items-center gap-3 rounded-2xl border p-3"
                  >
                    <label className="flex min-w-0 flex-1 items-start gap-3">
                      <Checkbox
                        className="mt-0.5"
                        checked={isChosen(s)}
                        disabled={!!s.blocked || busy}
                        onCheckedChange={(v) =>
                          setChosen({ ...chosen, [s.key]: v === true })
                        }
                      />
                      <span className="min-w-0">
                        <span className="flex flex-wrap items-center gap-2 font-medium">
                          {s.name}
                          {!s.was_on && (
                            <Badge variant="secondary">{t("désactivée")}</Badge>
                          )}
                        </span>
                        <span className="block text-sm text-muted-foreground">
                          {text(s)}
                        </span>
                        {s.blocked && (
                          <span className="block text-xs text-warning">
                            {t("À recopier à la main : {why}", {
                              why: s.blocked,
                            })}
                          </span>
                        )}
                      </span>
                    </label>
                    <EnabledSwitch schedule={s} disabled={busy} />
                  </div>
                ))}
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <span className="text-xs text-muted-foreground">
                    {view.last_sync
                      ? t("Lues chez Airzone {when}", {
                          when: relativeTime(view.last_sync),
                        })
                      : ""}
                  </span>
                  <Confirm
                    title={t("Recopier et désactiver chez Airzone ?")}
                    description={t(
                      "Breezone crée les automatismes, puis désactive ces programmations dans votre compte Airzone. Elles n'y sont pas supprimées : vous pourrez les rendre à Airzone d'ici."
                    )}
                    onConfirm={() => copy.mutate(keys)}
                  >
                    <Button disabled={busy || keys.length === 0}>
                      {copy.isPending ? (
                        <Loader2 className="animate-spin" />
                      ) : (
                        <Copy />
                      )}
                      {t("Recopier en automatismes ({n})", { n: keys.length })}
                    </Button>
                  </Confirm>
                </div>
              </div>
            )}
            {copied.length > 0 && (
              <div className="grid gap-2">
                <h4 className="text-sm font-medium text-muted-foreground">
                  {t("Déjà recopiées")}
                </h4>
                {copied.map((s) => (
                  <div
                    key={s.key}
                    className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border p-3"
                  >
                    <div className="min-w-0 flex-1 basis-60">
                      <div className="flex flex-wrap items-center gap-2 font-medium">
                        {s.name}
                        {s.enabled && (
                          <Badge className="bg-warning/15 text-warning">
                            {t("encore active chez Airzone")}
                          </Badge>
                        )}
                      </div>
                      <div className="text-sm text-muted-foreground">
                        {text(s)}
                      </div>
                      <div className="mt-1 flex flex-wrap gap-x-4 gap-y-1 text-sm">
                        {s.copies.map((c) => (
                          <Link
                            key={c.id}
                            to={`/programmations?automation=${c.id}`}
                            className="inline-flex items-center gap-1 text-primary hover:underline"
                          >
                            <ArrowRight className="size-3.5" /> {c.name}
                            {!c.enabled && ` (${t("désactivé")})`}
                          </Link>
                        ))}
                      </div>
                    </div>
                    <Confirm
                      title={t("Rendre « {name} » à Airzone ?", {
                        name: s.name,
                      })}
                      description={t(
                        "Ses automatismes sont désactivés, et la programmation est réactivée dans votre compte Airzone."
                      )}
                      onConfirm={() => restore.mutate([s.key])}
                    >
                      <Button size="sm" variant="ghost" disabled={busy}>
                        <Undo2 /> {t("Rendre à Airzone")}
                      </Button>
                    </Confirm>
                  </div>
                ))}
              </div>
            )}
          </>
        )}
      </CardContent>
    </Card>
  )
}
