import { useState } from "react"
import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { ExternalLink, Plus, Trash2, X } from "lucide-react"
import type {
  ComfortLevel,
  ComfortPlan,
  ComfortProfile,
  ComfortProfileInput,
  ComfortRoom,
} from "@/lib/api"
import { api, currentUser } from "@/lib/api"
import {
  COMFORT_COLORS,
  MAX_COMFORT_PROFILES,
  comfortColor,
  comfortColumns,
  comfortDevices,
  daysRange,
  isQuiet,
  setsSomething,
  suggestedProfiles,
  type ComfortColumns,
} from "@/lib/comfort"
import { errorText, formatTemp } from "@/lib/format"
import { HEATER_MODES, isMode, type HeaterMode } from "@/lib/heaters"
import { t } from "@/lib/i18n"
import { useOwnRooms } from "@/lib/selected-installation"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { ruleSentence } from "@/components/automations/sentence"
import { DAYS, Pick, type Option } from "@/components/automations/fields"
import {
  ComfortLegend,
  HourAxis,
  comfortText,
  useComfortProfiles,
} from "@/components/comfort-plan"
import { HEATER_MODE_LABEL } from "@/components/heaters"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Skeleton } from "@/components/ui/skeleton"

const DAY = 24 * 60
const SETPOINTS = Array.from({ length: 41 }, (_, i) => 10 + i / 2)

const degrees = (v: number) => formatTemp(v, v % 1 ? 1 : 0)

/** A setpoint, off, or nothing (`none`: how nothing is said). */
function LevelPick({
  value,
  none,
  onChange,
}: {
  value: ComfortLevel | undefined
  none: string
  onChange: (v: ComfortLevel) => void
}) {
  const steps = [
    ...new Set([...SETPOINTS, ...(typeof value === "number" ? [value] : [])]),
  ].sort((a, b) => a - b)
  return (
    <Pick
      value={value == null ? "none" : String(value)}
      onChange={(v) =>
        onChange(v === "none" ? null : v === "off" ? "off" : Number(v))
      }
      options={[
        ["none", none],
        ["off", t("Éteindre")],
        ...steps.map((s): Option => [String(s), degrees(s)]),
      ]}
      className="w-full"
    />
  )
}

function HeaterPick({
  value,
  none,
  onChange,
}: {
  value: string | null | undefined
  none: string
  onChange: (v: HeaterMode | null) => void
}) {
  return (
    <Pick
      value={value ?? "none"}
      onChange={(v) => onChange(isMode(v) ? v : null)}
      options={[
        ["none", none],
        ...HEATER_MODES.filter((m) => m !== "schedule").map((m): Option => [
          m,
          HEATER_MODE_LABEL[m],
        ]),
      ]}
      className="w-full"
    />
  )
}

function Field({
  label,
  children,
}: {
  label: string
  children: React.ReactNode
}) {
  return (
    <div className="grid content-start gap-1.5">
      <span className="text-xs text-muted-foreground">{label}</span>
      {children}
    </div>
  )
}

type Draft = ComfortProfileInput & { id?: number; key: string }

const draftOf = (p: ComfortProfile): Draft => ({
  id: p.id,
  key: `p${p.id}`,
  name: p.name,
  color: p.color,
  mode: p.mode ?? null,
  heat: p.heat ?? null,
  cool: p.cool ?? null,
  heater: p.heater ?? null,
  rooms: p.rooms ?? [],
})

/** "Chambre : 18°, Confort -2 · Bureau : rien". */
function roomsText(d: Draft, name: (id: number) => string) {
  return d.rooms
    .map((r) => {
      const levels = [r.heat, r.cool].flatMap((l) =>
        l == null ? [] : [l === "off" ? t("Éteindre") : degrees(l)]
      )
      const sets = [
        ...levels,
        ...(isMode(r.heater) ? [HEATER_MODE_LABEL[r.heater]] : []),
      ]
      return t("{zone} : {actions}", {
        zone: name(r.room_id),
        actions: r.leave
          ? t("Ne rien changer")
          : sets.join(", ") || t("Comme le profil"),
      })
    })
    .join(" · ")
}

/** What the rooms have instead of the rest of the home. */
function RoomsDialog({
  draft,
  columns,
  rooms,
  onChange,
  onClose,
}: {
  draft: Draft
  columns: ComfortColumns
  /** The rooms with something to heat or cool. */
  rooms: { id: number; name: string }[]
  onChange: (rooms: ComfortRoom[]) => void
  onClose: () => void
}) {
  const left = rooms.filter((r) => !draft.rooms.some((x) => x.room_id === r.id))
  const same = t("Comme le profil")
  const set = (i: number, r: ComfortRoom) =>
    onChange(draft.rooms.map((x, j) => (j === i ? r : x)))
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[90svh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle>
            {t("{name} : exceptions par pièce", { name: draft.name })}
          </DialogTitle>
          <DialogDescription>
            {t("Les autres pièces suivent le profil.")}
          </DialogDescription>
        </DialogHeader>
        <div className="grid gap-3">
          {draft.rooms.map((r, i) => (
            <div key={r.room_id} className="grid gap-3 rounded-2xl border p-3">
              <div className="flex items-center justify-between gap-2">
                <b className="font-medium">
                  {rooms.find((x) => x.id === r.room_id)?.name ??
                    t("Pièce supprimée")}
                </b>
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={t("Retirer")}
                  onClick={() =>
                    onChange(draft.rooms.filter((_, j) => j !== i))
                  }
                >
                  <X />
                </Button>
              </div>
              <div className="grid gap-3 sm:grid-cols-2">
                <Field label={t("Dans cette pièce")}>
                  <Pick
                    value={r.leave ? "leave" : "set"}
                    onChange={(v) =>
                      set(i, {
                        room_id: r.room_id,
                        ...(v === "leave" ? { leave: true } : {}),
                      })
                    }
                    options={[
                      ["set", t("Un autre réglage")],
                      ["leave", t("Ne rien changer")],
                    ]}
                    className="w-full"
                  />
                </Field>
                {!r.leave && columns.zones && (
                  <Field label={t("Chauffage")}>
                    <LevelPick
                      value={r.heat}
                      none={same}
                      onChange={(heat) => set(i, { ...r, heat })}
                    />
                  </Field>
                )}
                {!r.leave && columns.cools && (
                  <Field label={t("Climatisation")}>
                    <LevelPick
                      value={r.cool}
                      none={same}
                      onChange={(cool) => set(i, { ...r, cool })}
                    />
                  </Field>
                )}
                {!r.leave && columns.heaters && (
                  <Field label={t("Radiateurs à fil pilote")}>
                    <HeaterPick
                      value={r.heater}
                      none={same}
                      onChange={(heater) => set(i, { ...r, heater })}
                    />
                  </Field>
                )}
              </div>
            </div>
          ))}
          {left.length > 0 && (
            <Pick
              value=""
              placeholder={t("Ajouter une pièce…")}
              onChange={(v) =>
                onChange([...draft.rooms, { room_id: Number(v) }])
              }
              options={left.map((r): Option => [String(r.id), r.name])}
              className="w-full sm:w-64"
            />
          )}
        </div>
        <DialogFooter>
          <Button onClick={onClose}>{t("Terminé")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

/** The profiles, written by the administrators; three are proposed to a home that has none. */
function ProfilesCard({
  profiles,
  columns,
  rooms,
  admin,
}: {
  profiles: ComfortProfile[]
  columns: ComfortColumns
  rooms: { id: number; name: string }[]
  admin: boolean
}) {
  const qc = useQueryClient()
  const saved = profiles.map(draftOf)
  const first = (): Draft[] =>
    profiles.length || !admin
      ? saved
      : suggestedProfiles(columns).map((p, i) => ({ ...p, key: `s${i}` }))
  const [drafts, setDrafts] = useState<Draft[]>(first)
  const [seen, setSeen] = useState(profiles)
  const [exceptions, setExceptions] = useState<number | null>(null)
  if (seen !== profiles) {
    setSeen(profiles)
    setDrafts(first())
  }
  const issue = drafts.find((d) => !d.name.trim() || !setsSomething(d))
  const changed = JSON.stringify(drafts) !== JSON.stringify(saved)
  const save = useMutation({
    mutationFn: async () => {
      const body = (d: Draft): ComfortProfileInput => ({
        name: d.name.trim(),
        color: d.color,
        mode: d.mode,
        heat: d.heat,
        cool: d.cool,
        heater: d.heater,
        rooms: d.rooms,
      })
      for (const p of saved)
        if (!drafts.some((d) => d.id === p.id))
          await api.deleteComfortProfile(p.id!)
      for (const d of drafts) {
        const before = saved.find((p) => p.id === d.id)
        if (!d.id) await api.createComfortProfile(body(d))
        else if (JSON.stringify(before) !== JSON.stringify(d))
          await api.saveComfortProfile(d.id, body(d))
      }
    },
    onSuccess: () => toast.success(t("Profils enregistrés")),
    onError: (e) => toast.error(errorText(e)),
    onSettled: () => {
      qc.invalidateQueries({ queryKey: ["comfort-profiles"] })
      qc.invalidateQueries({ queryKey: ["comfort-plan"] })
      qc.invalidateQueries({ queryKey: ["device-comfort"] })
    },
  })
  const set = (i: number, patch: Partial<Draft>) =>
    setDrafts(drafts.map((d, j) => (j === i ? { ...d, ...patch } : d)))
  const roomName = (id: number) =>
    rooms.find((r) => r.id === id)?.name ?? t("Pièce supprimée")
  const keep = t("Ne pas changer")
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <CardTitle>{t("Profils")}</CardTitle>
          {admin && (
            <div className="flex gap-2">
              <Button
                variant="outline"
                size="sm"
                disabled={drafts.length >= MAX_COMFORT_PROFILES}
                onClick={() =>
                  setDrafts([
                    ...drafts,
                    {
                      ...suggestedProfiles(columns)[0],
                      key: `n${Date.now()}`,
                      name: t("Profil {n}", { n: drafts.length + 1 }),
                      color:
                        COMFORT_COLORS[drafts.length % COMFORT_COLORS.length],
                    },
                  ])
                }
              >
                <Plus /> {t("Ajouter un profil")}
              </Button>
              <Button
                size="sm"
                disabled={!changed || !!issue || save.isPending}
                onClick={() => save.mutate()}
              >
                {t("Enregistrer")}
              </Button>
            </div>
          )}
        </div>
        {issue ? (
          <CardDescription className="text-destructive">
            {!issue.name.trim()
              ? t("Chaque profil a besoin d'un nom.")
              : t(
                  "« {name} » ne règle rien : choisissez au moins un réglage.",
                  {
                    name: issue.name,
                  }
                )}
          </CardDescription>
        ) : (
          admin &&
          profiles.length === 0 &&
          drafts.length > 0 && (
            <CardDescription>
              {t(
                "Trois profils pour commencer : ajustez-les, puis enregistrez."
              )}
            </CardDescription>
          )
        )}
      </CardHeader>
      <CardContent className="grid gap-3">
        {drafts.length === 0 && (
          <p className="py-4 text-sm text-muted-foreground">
            {t("Aucun profil pour l'instant.")}
          </p>
        )}
        {drafts.map((d, i) => {
          const view = profiles.find((p) => p.id === d.id)
          const uses = [...(view?.automations ?? []), ...(view?.scenes ?? [])]
          return (
            <fieldset
              key={d.key}
              disabled={!admin}
              className="grid gap-3 rounded-2xl border p-4"
            >
              <div className="flex flex-wrap items-center gap-3">
                <div
                  className="flex items-center gap-1.5"
                  role="group"
                  aria-label={t("Couleur")}
                >
                  {COMFORT_COLORS.map((c) => (
                    <button
                      key={c}
                      type="button"
                      aria-label={t("Couleur {c}", { c })}
                      aria-pressed={d.color === c}
                      onClick={() => set(i, { color: c })}
                      className={cn(
                        "size-4 rounded-full border",
                        d.color === c &&
                          "ring-2 ring-primary ring-offset-2 ring-offset-background",
                        !admin && d.color !== c && "hidden"
                      )}
                      style={{ background: c }}
                    />
                  ))}
                </div>
                <Input
                  aria-label={t("Nom du profil")}
                  className="min-w-40 flex-1"
                  maxLength={60}
                  value={d.name}
                  onChange={(e) => set(i, { name: e.target.value })}
                />
                {admin && (
                  <Button
                    variant="ghost"
                    size="icon"
                    className="text-destructive"
                    aria-label={t("Supprimer {name}", { name: d.name })}
                    onClick={() => setDrafts(drafts.filter((_, j) => j !== i))}
                  >
                    <Trash2 />
                  </Button>
                )}
              </div>
              <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
                {columns.zones && (
                  <Field label={t("Mode des zones et clims")}>
                    <Pick
                      value={d.mode ?? "none"}
                      onChange={(v) =>
                        set(i, {
                          mode: v === "heat" || v === "cool" ? v : null,
                        })
                      }
                      options={[
                        ["none", keep],
                        ["heat", t("Chaud")],
                        ...(columns.cools || d.mode === "cool"
                          ? [["cool", t("Froid")] as Option]
                          : []),
                      ]}
                      className="w-full"
                    />
                  </Field>
                )}
                {columns.zones && (
                  <Field label={t("Chauffage")}>
                    <LevelPick
                      value={d.heat}
                      none={keep}
                      onChange={(heat) => set(i, { heat })}
                    />
                  </Field>
                )}
                {columns.cools && (
                  <Field label={t("Climatisation")}>
                    <LevelPick
                      value={d.cool}
                      none={keep}
                      onChange={(cool) => set(i, { cool })}
                    />
                  </Field>
                )}
                {columns.heaters && (
                  <Field label={t("Radiateurs à fil pilote")}>
                    <HeaterPick
                      value={d.heater}
                      none={keep}
                      onChange={(heater) => set(i, { heater })}
                    />
                  </Field>
                )}
              </div>
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
                <span>
                  {uses.length
                    ? t("Utilisé par {names}", {
                        names: uses.map((u) => u.name).join(" · "),
                      })
                    : t("Pas encore utilisé")}
                </span>
                {(rooms.length > 1 || d.rooms.length > 0) && (
                  <Button
                    variant="link"
                    size="sm"
                    className="h-auto p-0 whitespace-normal"
                    onClick={() => setExceptions(i)}
                  >
                    {d.rooms.length
                      ? roomsText(d, roomName)
                      : t("+ Exception par pièce")}
                  </Button>
                )}
              </div>
            </fieldset>
          )
        })}
        {columns.zones && (
          <p className="text-xs text-muted-foreground">
            {t(
              "Mode « Ne pas changer » : chaque zone prend la température du mode en cours, chaud ou froid. Avec « Chaud » ou « Froid », le profil change aussi le mode ; dans une installation Airzone, il vaut pour tout le système."
            )}
          </p>
        )}
        <p className="text-xs text-muted-foreground">
          {t(
            "Un profil n'allume pas ce qui est éteint, sauf si un profil l'avait éteint."
          )}
        </p>
      </CardContent>
      {exceptions !== null && drafts[exceptions] && (
        <RoomsDialog
          draft={drafts[exceptions]}
          columns={columns}
          rooms={rooms}
          onChange={(r) => set(exceptions, { rooms: r })}
          onClose={() => setExceptions(null)}
        />
      )}
    </Card>
  )
}

const hm = (m: number) =>
  `${Math.floor(m / 60)} h${m % 60 ? ` ${String(m % 60).padStart(2, "0")}` : ""}`

/** What the automations plan for the whole home over a week. */
function PlanCard({ profiles }: { profiles: ComfortProfile[] }) {
  const plan = useQuery({
    queryKey: ["comfort-plan"],
    queryFn: api.comfortPlan,
  })
  const { week, automations }: ComfortPlan = plan.data ?? {
    week: [],
    automations: [],
  }
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <div className="flex flex-wrap items-start justify-between gap-2">
          <div>
            <CardTitle>{t("Ce que prévoient les automatismes")}</CardTitle>
            <CardDescription>
              {t("Pour toute la maison. Ils se règlent dans Automatismes.")}
            </CardDescription>
          </div>
          <Link
            to="/programmations"
            className="text-sm text-muted-foreground hover:underline"
          >
            {t("Automatismes")} ›
          </Link>
        </div>
      </CardHeader>
      <CardContent className="grid gap-4">
        {plan.isLoading ? (
          <Skeleton className="h-32 w-full rounded-2xl" />
        ) : automations.length === 0 && week.length === 0 ? (
          <p className="rounded-2xl border border-dashed p-6 text-center text-sm text-muted-foreground">
            {t(
              "Aucun automatisme ne suit encore un profil : partez d'une recette ci-dessus."
            )}
          </p>
        ) : (
          <>
            {week.length > 0 && (
              <div className="grid items-center gap-x-3 gap-y-2 sm:grid-cols-[8rem_minmax(0,1fr)]">
                {week.map((w) => (
                  <div key={w.days.join()} className="contents">
                    <span className="text-sm">{daysRange(w.days, DAYS)}</span>
                    <div className="relative h-11 overflow-hidden rounded-xl bg-muted/40">
                      {w.segments.map((s) => {
                        const words = comfortText(s.effect, profiles)
                        return (
                          <div
                            key={s.start}
                            title={`${hm(s.start)} – ${hm(s.end)}${words ? ` · ${words}` : ""}`}
                            className={cn(
                              "absolute inset-y-0 flex flex-col justify-center overflow-hidden border-r border-background px-2 text-[11px]",
                              isQuiet(s.effect)
                                ? "text-muted-foreground"
                                : "text-primary-foreground"
                            )}
                            style={{
                              left: `${(s.start / DAY) * 100}%`,
                              width: `${((s.end - s.start) / DAY) * 100}%`,
                              background: comfortColor(s.effect, profiles),
                            }}
                          >
                            <b className="truncate">{words}</b>
                            {s.effect && (
                              <span className="truncate tabular-nums opacity-80">
                                {hm(s.start)} – {hm(s.end)}
                              </span>
                            )}
                          </div>
                        )
                      })}
                    </div>
                  </div>
                ))}
                <span className="hidden sm:block" />
                <HourAxis />
              </div>
            )}
            <ComfortLegend profiles={profiles} />
            <div className="grid gap-2">
              {automations.map((a) => (
                <div
                  key={a.id}
                  className={cn(
                    "flex flex-wrap items-center justify-between gap-3 rounded-2xl border px-4 py-3",
                    !a.enabled && "opacity-60"
                  )}
                >
                  <div className="min-w-0 flex-1 basis-60">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-medium">{a.name}</span>
                      {a.enabled ? (
                        <Badge className="bg-success/15 text-success">
                          {t("actif")}
                        </Badge>
                      ) : (
                        <Badge variant="secondary">{t("désactivé")}</Badge>
                      )}
                    </div>
                    <p className="text-sm text-muted-foreground">
                      {ruleSentence(a.summary)}{" "}
                      {!a.placed && t("Sans heure fixe, donc hors des barres.")}
                    </p>
                  </div>
                  <Button variant="ghost" size="sm" asChild>
                    <Link to={`/programmations?automation=${a.id}`}>
                      {t("Ouvrir")} <ExternalLink />
                    </Link>
                  </Button>
                </div>
              ))}
            </div>
            <p className="text-xs text-muted-foreground">
              {t(
                "Les conditions qui ne se savent qu'au moment venu (présence, mesure, appareil) sont supposées vraies."
              )}
            </p>
          </>
        )}
      </CardContent>
    </Card>
  )
}

/** Confort thermique › Profils: what the heating and the cooling are set to, and when. */
export function ComfortProfilesPage() {
  const admin = currentUser()?.role === "admin"
  const profiles = useComfortProfiles()
  const status = useQuery({ queryKey: ["status"], queryFn: api.status })
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  const own = useOwnRooms()
  const mine = comfortDevices(devices.data ?? [], status.data ?? [])
  const columns = comfortColumns(mine, status.data ?? [])
  const rooms = (own ?? []).filter((r) => mine.some((d) => d.room_id === r.id))
  const ready = profiles.isSuccess && status.isSuccess && !!own
  return (
    <>
      <div className="mb-1 text-sm text-muted-foreground">
        <Link to="/climatisation" className="hover:underline">
          {t("Confort thermique")}
        </Link>{" "}
        › {t("Profils")}
      </div>
      <PageHeader
        title={t("Profils de confort")}
        description={t(
          "Ce que chaque appareil doit tenir. Quand les suivre, ce sont les automatismes qui le disent."
        )}
      />
      <div className="grid gap-4">
        {!!profiles.data?.length && mine.length > 0 && (
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-sm text-muted-foreground">
              {t("Nouvel automatisme :")}
            </span>
            {(
              [
                ["comfort-week", t("Matin et soir")],
                ["comfort-away", t("Maison vide")],
              ] as const
            ).map(([id, label]) => (
              <Button key={id} size="sm" variant="outline" asChild>
                <Link to={`/programmations?recette=${id}`}>
                  <Plus /> {label}
                </Link>
              </Button>
            ))}
          </div>
        )}
        {profiles.isError ? (
          <p className="text-sm text-destructive">
            {errorText(profiles.error)}
          </p>
        ) : !ready ? (
          <Skeleton className="h-48 w-full rounded-3xl" />
        ) : mine.length === 0 ? (
          <p className="rounded-3xl border border-dashed p-6 text-center text-sm text-muted-foreground">
            {t("Ni chauffage ni climatisation dans cette maison.")}
          </p>
        ) : (
          <>
            <ProfilesCard
              profiles={profiles.data}
              columns={columns}
              rooms={rooms}
              admin={admin}
            />
            <PlanCard profiles={profiles.data} />
          </>
        )}
      </div>
    </>
  )
}
