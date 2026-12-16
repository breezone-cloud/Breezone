import { useState } from "react"
import { Link } from "react-router"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import {
  closestCenter,
  DndContext,
  KeyboardSensor,
  PointerSensor,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core"
import {
  arrayMove,
  SortableContext,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable"
import { CSS } from "@dnd-kit/utilities"
import {
  AppWindow,
  ChevronDown,
  ChevronUp,
  GripVertical,
  Heater,
  Pencil,
  Plus,
  ToggleRight,
  X,
  ZapOff,
} from "lucide-react"
import {
  api,
  currentUser,
  type DeviceView,
  type Room,
  type ShedAction,
  type ShedEvent,
  type SheddingView,
} from "@/lib/api"
import { brand } from "@/lib/brands"
import { errorText, number, time, watts } from "@/lib/format"
import { t, tn } from "@/lib/i18n"
import { isMode } from "@/lib/heaters"
import { useOwnRooms } from "@/lib/selected-installation"
import {
  lineEntries,
  shedLines,
  useShedding,
  type ShedLine,
} from "@/lib/shedding"
import { cn } from "@/lib/utils"
import { HEATER_MODE_LABEL, HoldFlag } from "@/components/heaters"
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
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Slider } from "@/components/ui/slider"
import { Switch } from "@/components/ui/switch"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"

const isAdmin = () => currentUser()?.role === "admin"

const ACTION_LABEL: Record<ShedAction, string> = {
  eco: t("Éco"),
  frost: t("Hors-gel"),
  off: t("Arrêt"),
}

const kw = (w: number) => `${number(w / 1000, 1)} kW`
const limitW = (v: SheddingView) =>
  v.power_kva ? (v.power_kva * 1000 * v.threshold) / 100 : null

/** The band of the Confort thermique page while devices are shed. */
export function SheddingBanner({ heaters }: { heaters: DeviceView[] }) {
  const view = useShedding().data
  if (!view?.enabled) return null
  const shed = view.holds.filter(
    (h) => h.reason === "shed" && heaters.some((d) => d.id === h.device_id)
  )
  if (shed.length === 0) return null
  const names = view.devices
    .filter((d) => shed.some((h) => h.device_id === d.device_id))
    .map((d) => d.name)
  const since = Math.min(...shed.map((h) => h.since))
  return (
    <div className="mb-6 flex flex-wrap items-center gap-4 rounded-3xl border border-warning/40 bg-warning/5 p-4">
      <div className="flex size-10 shrink-0 items-center justify-center rounded-2xl bg-warning/15 text-warning">
        <ZapOff className="size-5" />
      </div>
      <div className="min-w-0 flex-1">
        <div className="font-semibold">{t("Délestage en cours")}</div>
        <p className="text-sm text-muted-foreground">
          {[
            view.grid !== null && view.power_kva
              ? t("La maison tire {kw} pour {kva} kVA souscrits.", {
                  kw: kw(view.grid),
                  kva: number(view.power_kva, 1),
                })
              : null,
            t(
              "{names} cèdent depuis {time} et reprennent leur mode dès que la marge revient.",
              { names: names.join(", "), time: time(since) }
            ),
          ]
            .filter(Boolean)
            .join(" ")}
        </p>
      </div>
      <Button asChild variant="outline" className="rounded-xl">
        <Link to="/energie">{t("Voir le délestage")}</Link>
      </Button>
    </div>
  )
}

/** A line of the journal of the day. */
function eventText(e: ShedEvent, rooms: Room[]) {
  const room = rooms.find((r) => r.id === e.room_id)?.name ?? e.name
  const mode = e.mode && isMode(e.mode) ? HEATER_MODE_LABEL[e.mode] : null
  switch (e.kind) {
    case "shed":
      return mode
        ? t("{name} en {mode}", { name: e.name, mode })
        : t("{name} coupé", { name: e.name })
    case "restored":
      return mode
        ? t("Marge revenue : {name} reprend {mode}", { name: e.name, mode })
        : t("Marge revenue : {name} reprend", { name: e.name })
    case "window_open":
      return t("{room} : fenêtre ouverte, Hors-gel", { room })
    case "window_closed":
      return t("{room} : fenêtre fermée", { room })
  }
}

const STATE_TEXT: Record<ShedLine["state"], string> = {
  shed: t("Délesté"),
  window: t("Fenêtre ouverte"),
  ready: t("En marche"),
  idle: t("Ne chauffe pas"),
  offline: t("indisponible"),
}

function LineIcon({ line }: { line: ShedLine }) {
  const Icon = line.kind === "heater" ? Heater : ToggleRight
  return <Icon className="size-4 shrink-0 text-muted-foreground" />
}

function lineDetail(line: ShedLine) {
  return [
    line.kind === "relay"
      ? t("Relais")
      : tn(line.devices.length, "{n} radiateur", "{n} radiateurs"),
    ...(line.power !== null ? [watts(line.power)] : []),
  ].join(" · ")
}

/** The power drawn against the subscription, with the threshold. */
function Gauge({ view }: { view: SheddingView }) {
  const max = (view.power_kva ?? 0) * 1000
  const limit = limitW(view)
  if (!max || limit === null) return null
  const grid = Math.max(0, view.grid ?? 0)
  const over = grid > limit
  return (
    <div>
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <div className="text-sm text-muted-foreground">
            {t("Puissance tirée maintenant")}
          </div>
          <div
            className={cn(
              "tabular text-4xl font-semibold tracking-tight",
              over && "text-warning"
            )}
          >
            {view.grid !== null ? kw(grid) : "–"}
          </div>
        </div>
        <div className="text-right text-xs text-muted-foreground">
          <div>
            {t("Abonnement {kva} kVA", { kva: number(view.power_kva ?? 0, 1) })}
          </div>
          <div>{t("Délester au-delà de {n} %", { n: view.threshold })}</div>
        </div>
      </div>
      <div
        className="relative mt-4 h-2.5 rounded-full bg-muted"
        role="meter"
        aria-valuemin={0}
        aria-valuemax={max}
        aria-valuenow={grid}
        aria-label={t("Puissance tirée")}
      >
        <div
          className="h-full rounded-full bg-gradient-to-r from-success via-warning to-destructive"
          style={{ width: `${Math.min(100, (grid / max) * 100)}%` }}
        />
        <div
          className="absolute -top-1 h-4.5 w-0.5 rounded bg-foreground"
          style={{ left: `${(limit / max) * 100}%` }}
        />
      </div>
      <div className="mt-2 flex justify-between text-xs text-muted-foreground">
        <span>0</span>
        <span>
          {t("seuil {kw}", { kw: kw(limit) })} ·{" "}
          {t("{kva} kVA", { kva: number(view.power_kva ?? 0, 1) })}
        </span>
      </div>
    </div>
  )
}

const FOLD_KEY = "breezone.shedding.folded"

/** The block « Délestage » of the energy page: only while load shedding is switched on. */
export function SheddingBlock() {
  const view = useShedding().data
  const { rooms } = useRoomsOfView()
  const [folded, setFolded] = useState(
    () => localStorage.getItem(FOLD_KEY) === "1"
  )
  const [setup, setSetup] = useState(false)
  if (!view?.enabled) return null
  const lines = shedLines(view.devices, rooms)
  const shed = view.holds.filter((h) => h.reason === "shed")
  const fold = () => {
    localStorage.setItem(FOLD_KEY, folded ? "0" : "1")
    setFolded(!folded)
  }
  const summary =
    shed.length > 0
      ? [
          t("En cours depuis {time}", {
            time: time(Math.min(...shed.map((h) => h.since))),
          }),
          tn(shed.length, "{n} appareil délesté", "{n} appareils délestés"),
        ].join(" · ")
      : view.grid !== null && limitW(view) !== null
        ? t("{kw} tirés, seuil {limit}", {
            kw: kw(Math.max(0, view.grid)),
            limit: kw(limitW(view) ?? 0),
          })
        : t("Pas de mesure du réseau pour l'instant")
  return (
    <section>
      <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-baseline gap-3">
          <h2 className="text-lg font-semibold">{t("Délestage")}</h2>
          <span className="text-sm text-muted-foreground">{summary}</span>
        </div>
        <div className="flex items-center gap-1">
          {isAdmin() && (
            <Button
              variant="outline"
              className="rounded-xl"
              onClick={() => setSetup(true)}
            >
              <Pencil /> {t("Régler")}
            </Button>
          )}
          <Button
            variant="ghost"
            size="icon"
            className="rounded-full"
            aria-expanded={!folded}
            aria-label={folded ? t("Déplier") : t("Replier")}
            onClick={fold}
          >
            {folded ? <ChevronDown /> : <ChevronUp />}
          </Button>
        </div>
      </div>
      {!folded && (
        <div className="grid gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(0,1fr)]">
          <Card className="rounded-3xl">
            <CardContent className="flex flex-col gap-6 pt-6">
              {view.meter ? (
                <Gauge view={view} />
              ) : (
                <p className="text-sm text-muted-foreground">
                  {t(
                    "Sans compteur de la maison, Breezone ne voit pas la puissance tirée : rien ne sera délesté."
                  )}
                </p>
              )}
              <div>
                <div className="mb-2 flex flex-wrap items-baseline justify-between gap-2">
                  <h3 className="font-semibold">{t("Ordre de délestage")}</h3>
                  <span className="text-xs text-muted-foreground">
                    {t("Le premier cède en premier, il reprend en dernier")}
                  </span>
                </div>
                {lines.length === 0 ? (
                  <p className="text-sm text-muted-foreground">
                    {t("Aucun appareil dans la liste.")}
                  </p>
                ) : (
                  <ol className="divide-y">
                    {lines.map((l, i) => (
                      <li
                        key={l.key}
                        className="flex items-center gap-3 py-3 last:pb-0"
                      >
                        <span className="tabular flex size-6 shrink-0 items-center justify-center rounded-full bg-muted text-xs font-semibold">
                          {i + 1}
                        </span>
                        <LineIcon line={l} />
                        <div className="min-w-0 flex-1">
                          <div className="truncate font-medium">{l.name}</div>
                          <div className="text-xs text-muted-foreground">
                            {lineDetail(l)}
                          </div>
                        </div>
                        <span className="rounded-lg border px-2 py-1 text-xs">
                          {ACTION_LABEL[l.action]}
                        </span>
                        <span className="w-28 text-right text-xs">
                          {l.state === "shed" ? (
                            <HoldFlag reason="shed" />
                          ) : l.state === "window" ? (
                            <HoldFlag reason="window" />
                          ) : (
                            <span className="text-muted-foreground">
                              {STATE_TEXT[l.state]}
                            </span>
                          )}
                        </span>
                      </li>
                    ))}
                  </ol>
                )}
              </div>
            </CardContent>
          </Card>
          <Card className="rounded-3xl">
            <CardHeader>
              <CardTitle>{t("Aujourd'hui")}</CardTitle>
            </CardHeader>
            <CardContent className="flex flex-col gap-3 text-sm">
              {view.journal.length === 0 ? (
                <p className="text-muted-foreground">
                  {t("Rien n'a été délesté aujourd'hui.")}
                </p>
              ) : (
                <ul className="flex flex-col gap-2">
                  {view.journal.slice(0, 12).map((e, i) => (
                    <li key={i} className="grid grid-cols-[3.5rem_1fr] gap-2">
                      <span className="tabular text-muted-foreground">
                        {time(e.at)}
                      </span>
                      <span>{eventText(e, rooms)}</span>
                    </li>
                  ))}
                </ul>
              )}
              <p className="text-xs text-muted-foreground">
                {t(
                  "La borne de recharge garde son propre délestage (sa pince) ; Breezone ne la compte pas ici."
                )}
              </p>
            </CardContent>
          </Card>
        </div>
      )}
      {setup && (
        <SheddingSetup view={view} open={setup} onOpenChange={setSetup} />
      )}
    </section>
  )
}

/** The rooms load shedding names: this server's own (its devices only). */
function useRoomsOfView(): { rooms: Room[] } {
  return { rooms: useOwnRooms() ?? [] }
}

/** The card « Délestage » of Settings › Electricity: switched on there, off by default. */
export function SheddingSettingsCard({
  installationId,
}: {
  installationId: number
}) {
  const qc = useQueryClient()
  const shedding = useShedding()
  const { rooms } = useRoomsOfView()
  const [setup, setSetup] = useState(false)
  const toggle = useMutation({
    mutationFn: (enabled: boolean) => api.setShedding({ enabled }),
    onSuccess: (v) => qc.setQueryData(["shedding"], v),
    onError: (e) => toast.error(errorText(e)),
  })
  const view = shedding.data
  // Load shedding follows the meter of this server's home: its contract only.
  if (!view || view.installation_id !== installationId) return null
  const admin = isAdmin()
  const limit = limitW(view)
  const lines = shedLines(view.devices, rooms)
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle>{t("Délestage")}</CardTitle>
          <CardDescription className="mt-1 max-w-2xl">
            {t(
              "Quand la maison approche de la puissance souscrite, Breezone baisse des radiateurs et coupe des relais, dans l'ordre choisi, pour éviter que le compteur ne disjoncte."
            )}
          </CardDescription>
        </div>
        <Switch
          checked={view.enabled}
          disabled={
            !admin || toggle.isPending || (!view.power_kva && !view.enabled)
          }
          onCheckedChange={(on) => toggle.mutate(on)}
          aria-label={t("Délestage")}
        />
      </CardHeader>
      <CardContent>
        {!view.power_kva ? (
          <p className="text-sm text-muted-foreground">
            {t(
              "Indiquez la puissance souscrite du contrat pour pouvoir activer le délestage."
            )}
          </p>
        ) : view.enabled ? (
          <div className="flex flex-wrap items-end justify-between gap-4">
            <div className="flex flex-wrap gap-8 text-sm">
              <div>
                <div className="text-muted-foreground">{t("Seuil")}</div>
                <div className="font-semibold">
                  {view.threshold} %{limit !== null ? ` · ${kw(limit)}` : ""}
                </div>
              </div>
              <div className="min-w-0">
                <div className="text-muted-foreground">{t("Appareils")}</div>
                <div className="font-semibold">
                  {lines.map((l) => l.name).join(", ") || "–"}
                </div>
              </div>
            </div>
            {admin && (
              <Button
                variant="outline"
                className="rounded-xl"
                onClick={() => setSetup(true)}
              >
                <Pencil /> {t("Régler")}
              </Button>
            )}
          </div>
        ) : (
          <p className="text-sm text-muted-foreground">
            {t(
              "Désactivé : Breezone ne touche à rien et le délestage n'apparaît nulle part."
            )}
          </p>
        )}
      </CardContent>
      {setup && (
        <SheddingSetup view={view} open={setup} onOpenChange={setSetup} />
      )}
    </Card>
  )
}

function SortableLine({
  line,
  index,
  onAction,
  onRemove,
}: {
  line: ShedLine
  index: number
  onAction: (a: ShedAction) => void
  onRemove: () => void
}) {
  const { attributes, listeners, setNodeRef, transform, transition } =
    useSortable({ id: line.key })
  return (
    <li
      ref={setNodeRef}
      style={{ transform: CSS.Transform.toString(transform), transition }}
      className="flex items-center gap-3 bg-popover py-3"
    >
      <button
        type="button"
        className="cursor-grab text-muted-foreground"
        aria-label={t("Déplacer {name}", { name: line.name })}
        {...attributes}
        {...listeners}
      >
        <GripVertical className="size-4" />
      </button>
      <span className="tabular flex size-6 shrink-0 items-center justify-center rounded-full bg-muted text-xs font-semibold">
        {index + 1}
      </span>
      <LineIcon line={line} />
      <div className="min-w-0 flex-1">
        <div className="truncate font-medium">{line.name}</div>
        <div className="text-xs text-muted-foreground">{lineDetail(line)}</div>
      </div>
      {line.kind === "relay" ? (
        <span className="rounded-lg border px-2 py-1 text-xs">
          {ACTION_LABEL.off}
        </span>
      ) : (
        <Select
          value={line.action}
          onValueChange={(v) => onAction(v as ShedAction)}
        >
          <SelectTrigger
            className="h-8 w-28 rounded-lg"
            aria-label={t("Action de {name}", { name: line.name })}
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {(["eco", "frost", "off"] as ShedAction[]).map((a) => (
              <SelectItem key={a} value={a}>
                {ACTION_LABEL[a]}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      )}
      <Button
        variant="ghost"
        size="icon"
        className="size-8 rounded-full"
        aria-label={t("Retirer {name}", { name: line.name })}
        onClick={onRemove}
      >
        <X />
      </Button>
    </li>
  )
}

/** « Régler le délestage »: the threshold and the devices, in their order. */
function SheddingSetup({
  view,
  open,
  onOpenChange,
}: {
  view: SheddingView
  open: boolean
  onOpenChange: (open: boolean) => void
}) {
  const qc = useQueryClient()
  const { rooms } = useRoomsOfView()
  const [threshold, setThreshold] = useState(view.threshold)
  const [lines, setLines] = useState(() => shedLines(view.devices, rooms))
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 4 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates })
  )
  const save = useMutation({
    mutationFn: () =>
      api.setShedding({
        enabled: view.enabled,
        threshold,
        devices: lineEntries(lines),
      }),
    onSuccess: (v) => {
      qc.setQueryData(["shedding"], v)
      toast.success(t("Délestage enregistré"))
      onOpenChange(false)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const offered = shedLines(view.candidates, rooms).filter(
    (c) => !lines.some((l) => l.key === c.key)
  )
  const kva = view.power_kva ?? 0
  const onDragEnd = (e: DragEndEvent) => {
    if (!e.over || e.active.id === e.over.id) return
    setLines((list) =>
      arrayMove(
        list,
        list.findIndex((l) => l.key === e.active.id),
        list.findIndex((l) => l.key === e.over!.id)
      )
    )
  }
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{t("Régler le délestage")}</DialogTitle>
          <DialogDescription>
            {t("Abonnement {kva} kVA, lu dans le contrat d'électricité.", {
              kva: number(kva, 1),
            })}
          </DialogDescription>
        </DialogHeader>
        <div className="flex flex-col gap-2">
          <div className="flex justify-between text-sm font-medium">
            <span>{t("Délester au-delà de")}</span>
            <span className="tabular">
              {threshold} % · {kw((kva * 1000 * threshold) / 100)}
            </span>
          </div>
          <Slider
            min={70}
            max={100}
            step={1}
            value={[threshold]}
            onValueChange={(v) => setThreshold(v[0] ?? threshold)}
            aria-label={t("Délester au-delà de")}
          />
          <p className="text-xs text-muted-foreground">
            {t(
              "Entre 70 et 100 %. Le compteur coupe vers 100 % : garder une marge."
            )}
          </p>
        </div>
        <div>
          <div className="mb-1 flex items-center justify-between">
            <span className="text-sm font-medium">
              {t("Appareils, dans l'ordre")}
            </span>
            {offered.length > 0 && (
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button variant="ghost" size="sm">
                    <Plus /> {t("Ajouter")}
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end">
                  {offered.map((c) => (
                    <DropdownMenuItem
                      key={c.key}
                      onSelect={() => setLines((l) => [...l, c])}
                    >
                      <LineIcon line={c} /> {c.name}
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuContent>
              </DropdownMenu>
            )}
          </div>
          <DndContext
            sensors={sensors}
            collisionDetection={closestCenter}
            onDragEnd={onDragEnd}
          >
            <SortableContext
              items={lines.map((l) => l.key)}
              strategy={verticalListSortingStrategy}
            >
              <ol className="divide-y">
                {lines.map((l, i) => (
                  <SortableLine
                    key={l.key}
                    line={l}
                    index={i}
                    onAction={(action) =>
                      setLines((list) =>
                        list.map((x) =>
                          x.key === l.key ? { ...x, action } : x
                        )
                      )
                    }
                    onRemove={() =>
                      setLines((list) => list.filter((x) => x.key !== l.key))
                    }
                  />
                ))}
              </ol>
            </SortableContext>
          </DndContext>
          <p className="mt-2 text-xs text-muted-foreground">
            {t(
              "Un radiateur cède en Éco, Hors-gel ou Arrêt ; un relais s'arrête. Une pièce compte pour un seul appareil."
            )}
          </p>
        </div>
        <DialogFooter>
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            {t("Annuler")}
          </Button>
          <Button onClick={() => save.mutate()} disabled={save.isPending}>
            {t("Enregistrer")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

const DELAYS = [0, 1, 2, 5]

/** The section « Fenêtre ouverte » of the page of a room with a contact sensor. */
export function RoomWindowCard({
  roomId,
  devices,
}: {
  roomId: number | null
  devices: DeviceView[]
}) {
  const qc = useQueryClient()
  const view = useShedding().data
  const set = useMutation({
    mutationFn: (rule: { enabled: boolean; delay_minutes: number }) =>
      api.setRoomWindow(roomId ?? 0, rule),
    onSuccess: (v) => qc.setQueryData(["shedding"], v),
    onError: (e) => toast.error(errorText(e)),
  })
  const rule = view?.windows.find((w) => w.room_id === roomId)
  if (roomId === null || !rule) return null
  const contacts = devices.filter(
    (d) => d.room_id === roomId && d.traits.includes("sensor.contact@1")
  )
  const canDrive = devices.some(
    (d) => d.room_id === roomId && d.kind === "climate.heater" && d.can_control
  )
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle>{t("Fenêtre ouverte")}</CardTitle>
          <CardDescription className="mt-1">
            {t("Hors-gel tant qu'une fenêtre de la pièce reste ouverte.")}
          </CardDescription>
        </div>
        <Switch
          checked={rule.enabled}
          disabled={!canDrive || set.isPending}
          onCheckedChange={(enabled) =>
            set.mutate({ enabled, delay_minutes: rule.delay_minutes })
          }
          aria-label={t("Fenêtre ouverte : hors-gel")}
        />
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <ul className="divide-y">
          {contacts.map((d) => {
            const open = d.state?.open === true
            return (
              <li
                key={d.id}
                className="flex items-center gap-3 py-3 first:pt-0 last:pb-0"
              >
                <AppWindow className="size-4 text-muted-foreground" />
                <div className="min-w-0 flex-1">
                  <div className="truncate font-medium">{d.name}</div>
                  <div className="text-xs text-muted-foreground">
                    {brand(d.source)}
                  </div>
                </div>
                <span
                  className={cn(
                    "text-sm",
                    open ? "text-cool" : "text-muted-foreground"
                  )}
                >
                  {!d.available
                    ? t("indisponible")
                    : open
                      ? t("Ouverte")
                      : t("Fermée")}
                </span>
              </li>
            )
          })}
        </ul>
        {rule.enabled && (
          <div className="flex flex-wrap items-center justify-between gap-3">
            <span className="text-sm">{t("Après")}</span>
            <ToggleGroup
              type="single"
              variant="outline"
              size="sm"
              value={String(rule.delay_minutes)}
              disabled={!canDrive || set.isPending}
              onValueChange={(v) =>
                v && set.mutate({ enabled: true, delay_minutes: Number(v) })
              }
              aria-label={t("Délai avant le hors-gel")}
            >
              {DELAYS.map((m) => (
                <ToggleGroupItem key={m} value={String(m)}>
                  {m === 0 ? t("Tout de suite") : t("{n} min", { n: m })}
                </ToggleGroupItem>
              ))}
            </ToggleGroup>
          </div>
        )}
      </CardContent>
    </Card>
  )
}
