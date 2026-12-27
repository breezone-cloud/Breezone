import { useEffect, useRef, useState, type ReactNode } from "react"
import { ofThisServer, useChosenRooms } from "@/lib/selected-installation"
import { coverKind, coverText, coverView, isCover } from "@/lib/covers"
import { RoomSelect } from "@/components/room-select"
import { isInternet } from "@/lib/internet"
import { AccountCard, kindOf } from "@/components/account"
import { AddModuleDialog } from "@/components/add-module"
import { LibraryPanel } from "@/components/library-panel"
import { BrandTile } from "@/components/brand-tile"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  AirVent,
  BatteryMedium,
  Cloud,
  Download,
  ExternalLink,
  Blinds,
  Cctv,
  Cpu,
  CloudSun,
  Plug,
  Snowflake,
  Thermometer,
  ToggleRight,
  EyeOff,
  Fan,
  Flame,
  KeyRound,
  Lightbulb,
  Home,
  House,
  Loader2,
  Check,
  X,
  PlugZap,
  Plus,
  RefreshCw,
  Search,
  Speaker,
  Sun,
  Trash2,
  Undo2,
  Library,
  PackageOpen,
  Pencil,
  Zap,
  Tv,
  Hexagon,
  Sparkles,
  Gauge,
  Router,
  Car,
  Waves,
  Radio,
  Network,
  Music,
  Wifi,
  WashingMachine,
  HardDrive,
  Sprout,
  CalendarDays,
  PartyPopper,
  Recycle,
  Bluetooth,
} from "lucide-react"
import { Link, useSearchParams } from "react-router"
import { toast } from "sonner"
import type {
  AccountView,
  DeviceView,
  ModuleManifest,
  Room,
  SourceView,
  ZigbeeNetwork,
} from "@/lib/api"
import { api } from "@/lib/api"
import { CHARGER_STATUS, chargerStatus } from "@/lib/charger"
import { inverterCounting, isInverter } from "@/lib/solar"
import {
  choiceOf,
  inputOf,
  isCharger,
  lineStatus,
  measurable,
  suggestion,
  type LineChoice,
} from "@/lib/energy-lines"
import { cameraEvent, forecastText, sensorText } from "@/lib/sensors"
import { errorText, kwh, relativeTime, watts } from "@/lib/format"
import { cn } from "@/lib/utils"
import { lang, t } from "@/lib/i18n"
import { inUse, onlyPrices, withAccount } from "@/lib/module-catalog"
import { useContractModules } from "@/components/electricity/hooks"
import { useManifests } from "@/lib/use-manifests"
import { traitOf } from "@/lib/generic-device"
import { deviceType } from "@/lib/device-icons"
import { GenericControls } from "@/components/generic-controls"
import { Confirm } from "@/components/confirm"
import { AdapterCard, RadiosCard } from "@/components/radio-adapter"
import {
  ZigbeeCoordinatorCard,
  ZigbeePairCard,
  hostOf,
} from "@/components/zigbee-setup"
import { AddNetworkDevice, NetworkView } from "@/components/network-view"
import { holdsThread, ThreadCard } from "@/components/thread-card"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs"
import { ModuleSettingsCard } from "@/components/module-config"
import { brand } from "@/lib/brands"
import { HardwareSchedulesCard } from "@/components/hardware-schedules"
import { SettingsBlock } from "@/components/module-blocks"
import { SpeakerMembers } from "@/components/speaker-members"
import { GROUPS, GroupDetail, groupId } from "@/components/module-group"
import { RealtimeCard } from "@/components/realtime-areas"
import { SideMenu, SideMenuItem } from "@/components/side-menu"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Input } from "@/components/ui/input"
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Skeleton } from "@/components/ui/skeleton"
import { TRAIT } from "@/lib/traits.generated"

const STATE_LABEL: Record<SourceView["status"]["state"], string> = {
  online: t("Connecté"),
  offline: t("Injoignable"),
  error: t("Erreur"),
  disabled: t("Désactivé"),
  unknown: t("En attente"),
}

const has = (m: ModuleManifest | undefined, call: string) =>
  !!m?.optional_calls?.includes(call)

/** A light's state in a few words: "allumée · 50 %". */
function d_light(s: Record<string, unknown>) {
  if (
    typeof s.on !== "boolean" ||
    (s.reachable === undefined &&
      s.brightness === undefined &&
      s.color_temp === undefined)
  )
    return null
  if (s.reachable === false) return t("ne répond pas")
  if (!s.on) return t("éteinte")
  return typeof s.brightness === "number"
    ? t("allumée · {n} %", { n: s.brightness })
    : t("allumée")
}

/** The model, without repeating the source's name ("Shelly Pro 3EM (monophasé…)" → "monophasé…"). */
const wattsOf = (v: unknown) => (typeof v === "number" ? watts(v) : null)
const kwhOf = (v: unknown) => (typeof v === "number" ? kwh(v) : null)

/** The model, without repeating the source's name ("Shelly Pro 3EM (monophasé…)" → "monophasé…"). */
function modelDetail(source: SourceView) {
  const model = source.status.model
  if (!model || !model.startsWith(source.name)) return model
  const rest = model.slice(source.name.length).trim()
  return rest.replace(/^\((.*)\)$/, "$1") || null
}

/**
 * Zigbee2MQTT of the radio container, while it starts (it reaches its coordinator and, the first
 * time, forms the network): its source is waiting, not unreachable. Its state is read again meanwhile.
 */
function useZigbeeStarting(enabled: boolean) {
  const qc = useQueryClient()
  const setup = useQuery({
    queryKey: ["zigbee-setup"],
    queryFn: api.zigbeeSetup,
    refetchOnWindowFocus: false,
    enabled,
    refetchInterval: (q) =>
      q.state.data?.networks.some((n) => n.starting) ? 5000 : false,
  })
  const data = setup.data
  const starting = !!data?.networks.some((n) => n.starting)
  const wasStarting = useRef(false)
  useEffect(() => {
    if (starting || wasStarting.current)
      qc.invalidateQueries({ queryKey: ["sources"] })
    wasStarting.current = starting
    // Each new reading of the setup.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [setup.dataUpdatedAt])
  return (s: SourceView) =>
    s.status.state !== "online" &&
    !!data?.networks.some((n) => n.starting && n.host === s.config.host)
}

/** The coordinator of a Zigbee network of Breezone that should run and does not answer: Zigbee2MQTT stops as long as it cannot reach it. */
function useLostCoordinator(source: SourceView) {
  const host = source.config.host
  const setup = useQuery({
    queryKey: ["zigbee-setup"],
    queryFn: api.zigbeeSetup,
    refetchOnWindowFocus: false,
    enabled: !!host && source.status.state !== "online",
  })
  if (source.status.state !== "offline") return null
  const network = setup.data?.networks.find((n) => n.host === host)
  return network?.configured && !network.starting ? network.coordinator : null
}

/** What is shown of a source's state: one that starts waits, without an error. */
function shown(status: SourceView["status"], starting: boolean) {
  return starting
    ? { ...status, state: "unknown" as const, last_error: null }
    : status
}

function StateBadge({ status }: { status: SourceView["status"] }) {
  const tone =
    status.state === "online"
      ? "bg-success"
      : status.state === "offline" || status.state === "error"
        ? "bg-destructive"
        : "bg-muted-foreground"
  return (
    <Badge variant="outline" className="gap-1.5">
      <span className={`size-2 rounded-full ${tone}`} />
      {STATE_LABEL[status.state]}
    </Badge>
  )
}

/** One measure or relay of a source: its values, its name, and what it stands for. */
function DeviceRow({
  device,
  devices,
  rooms,
}: {
  device: DeviceView
  devices: DeviceView[]
  rooms: Room[]
}) {
  const qc = useQueryClient()
  const catalog = useQuery({ queryKey: ["traits"], queryFn: api.traits })
  // What it is (« Pont Zigbee », « Capteur d'ambiance »…): the trait of its kind, else its first.
  const kindTrait =
    device.traits.find((x) => x.split("@")[0] === device.kind) ??
    device.traits[0]
  const type = kindTrait && traitOf(catalog.data, kindTrait)?.label[lang()]
  // Draft while typing; otherwise the current name (which may change from elsewhere).
  const [draft, setDraft] = useState<string | null>(null)
  const name = draft ?? device.name
  const [labelDraft, setLabelDraft] = useState<string | null>(null)
  const save = useMutation({
    mutationFn: (input: Parameters<typeof api.updateDevice>[1]) =>
      api.updateDevice(device.id, input),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const ignore = useMutation({
    mutationFn: () =>
      api.setSourceTwin(device.source_id!, {
        reference: device.reference as string,
        choice: "ignore",
      }),
    onSuccess: (v) => {
      qc.setQueryData(["twins", device.source_id], v)
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  // While saving: what was chosen shows at once, with a spinner on its select.
  const pending = save.isPending ? save.variables : undefined
  const busy = (key: string) => !!pending && key in pending
  const role =
    pending && "role" in pending ? (pending.role ?? null) : device.role
  const measuresDevice =
    pending && "measures_device_id" in pending
      ? (pending.measures_device_id ?? null)
      : device.measures.device_id
  const measuresRoom =
    pending && "measures_room_id" in pending
      ? (pending.measures_room_id ?? null)
      : device.measures.room_id
  const spinner = (key: string) =>
    busy(key) && <Loader2 className="animate-spin text-muted-foreground" />
  const measuresEnergy = device.traits.some((x) =>
    x.startsWith("energy.power@")
  )
  const counting = isInverter(device) ? inverterCounting(device, devices) : null
  const status =
    measuresEnergy && !isInverter(device)
      ? (chargerStatusLine(device, devices) ??
        lineStatus(
          {
            ...device,
            role,
            measures: {
              ...device.measures,
              device_id: measuresDevice,
              room_id: measuresRoom,
            },
          },
          devices,
          rooms
        ))
      : null
  const s = device.state ?? {}
  const values = [
    d_light(s),
    isCover(device)
      ? `${coverKind(device)} · ${coverText(coverView(device))}`
      : null,
    device.traits.includes(TRAIT.button) && typeof s.buttons === "number"
      ? [
          t("{n} boutons", { n: s.buttons }),
          typeof s.last_button === "number" &&
            t("dernier appui : bouton {n}", { n: s.last_button }),
        ]
          .filter(Boolean)
          .join(" · ")
      : null,
    device.kind.startsWith("ventilation.") && typeof s.flow === "number"
      ? [
          t("{n} m³/h", { n: Math.round(s.flow) }),
          typeof s.level === "number" ? `${s.level} %` : null,
          s.boost === true ? t("boost") : null,
        ]
          .filter(Boolean)
          .join(" · ")
      : null,
    typeof s.status === "string"
      ? (CHARGER_STATUS[chargerStatus(s)] ?? s.status)
      : null,
    device.traits.includes(TRAIT.camera)
      ? [
          s.online === true ? t("en ligne") : t("hors ligne"),
          typeof s.last_event === "string" &&
            typeof s.last_event_at === "number" &&
            `${cameraEvent(s.last_event)} ${relativeTime(s.last_event_at)}`,
        ]
          .filter(Boolean)
          .join(" · ")
      : null,
    device.traits.some((x) =>
      /^(environment\.sensor@|generic\.sensor@|sensor\.)/.test(x)
    )
      ? sensorText(s)
      : null,
    wattsOf(s.power),
    device.traits.includes(TRAIT.solarForecast) ? forecastText(s) : null,
    typeof s.on === "boolean" && !d_light(s)
      ? s.on
        ? t("allumé")
        : t("éteint")
      : null,
    kwhOf(s.energy_in) &&
      t("{value} consommés", { value: kwhOf(s.energy_in)! }),
    typeof s.energy_out === "number" && s.energy_out > 0
      ? t("{value} injectés", { value: kwhOf(s.energy_out)! })
      : null,
    typeof s.energy_today === "number" &&
    !device.traits.includes(TRAIT.solarForecast)
      ? t("{value} aujourd'hui", { value: kwhOf(s.energy_today)! })
      : null,
    typeof s.session_energy === "number" && s.session_energy > 0
      ? t("{value} cette session", { value: kwhOf(s.session_energy)! })
      : null,
  ].filter(Boolean)

  return (
    <div className="grid gap-3 rounded-2xl border p-3 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center">
      <div className="min-w-0 space-y-1">
        <div className="flex items-center gap-1">
          <Input
            value={name}
            aria-label={t("Nom")}
            className="h-8 max-w-72 font-medium"
            onChange={(e) => setDraft(e.target.value)}
            onBlur={() => {
              if (draft !== null && draft.trim() !== device.name)
                save.mutate({ name: draft.trim() })
              setDraft(null)
            }}
          />
          {device.source_id !== null &&
            typeof device.reference === "string" && (
              <Confirm
                title={t("Ignorer « {name} » ?", { name: device.name })}
                description={t(
                  "Il perd son historique et ses réglages et reste grisé dans cette liste : vous pourrez le rétablir."
                )}
                onConfirm={() => ignore.mutate()}
              >
                <Button
                  variant="ghost"
                  size="icon"
                  className="size-8 text-muted-foreground"
                  title={t("Ignorer cet appareil")}
                  aria-label={t("Ignorer cet appareil")}
                  disabled={ignore.isPending}
                >
                  {ignore.isPending ? (
                    <Loader2 className="animate-spin" />
                  ) : (
                    <EyeOff />
                  )}
                </Button>
              </Confirm>
            )}
        </div>
        <div className="tabular text-xs text-muted-foreground">
          {[type, device.available ? values.join(" · ") : t("Indisponible")]
            .filter(Boolean)
            .join(" · ")}
        </div>
        {status && (
          <div
            className={cn(
              "flex items-center gap-1.5 text-xs",
              status.shown ? "text-success" : "text-muted-foreground"
            )}
          >
            <span
              className={cn(
                "size-1.5 rounded-full",
                status.shown ? "bg-success" : "bg-muted-foreground"
              )}
            />
            {status.text}
          </div>
        )}
        {status?.note && (
          <div className="rounded-lg bg-primary/10 px-2.5 py-1.5 text-xs">
            {status.note}
          </div>
        )}
        {/* A kind without a page of its own (a Zigbee bridge, a speaker): its controls are here. */}
        {device.available &&
          ["other", "speaker"].includes(deviceType(device).id) && (
            <div className="pt-2">
              <GenericControls
                d={device}
                detail={deviceType(device).id === "other"}
              />
            </div>
          )}
        {device.available && Array.isArray(s.member_ids) && (
          <SpeakerMembers device={device} devices={devices} />
        )}
      </div>
      {measuresEnergy && counting && (
        <div className="flex flex-wrap items-center justify-end gap-2">
          <div className="text-right text-sm">
            <div className="font-medium text-warning">
              {t("Production solaire")}
            </div>
            <div className="text-xs text-muted-foreground">
              {counting.counted
                ? counting.by
                  ? t("comptée par « {name} »", { name: counting.by.name })
                  : counting.forced
                    ? t("toujours comptée")
                    : t("comptée d'office")
                : t("non comptée : « {name} » mesure déjà la production", {
                    name: counting.overlap.name,
                  })}
            </div>
          </div>
          {(!counting.counted || counting.forced) && (
            <Select
              value={role === "solar" ? "always" : "auto"}
              onValueChange={(v) =>
                save.mutate({ role: v === "always" ? "solar" : null })
              }
            >
              <SelectTrigger className="w-48" aria-label={t("Rôle")}>
                {spinner("role")}
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <SelectItem value="auto">{t("Automatique")}</SelectItem>
                <SelectItem value="always">{t("Toujours compter")}</SelectItem>
              </SelectContent>
            </Select>
          )}
        </div>
      )}
      {measuresEnergy && !isInverter(device) && (
        <div className="flex flex-wrap items-center gap-2 sm:justify-end">
          {/* A charger counts by itself: only a line of a meter that measures it changes that. */}
          {!(isCharger(device) && role === null) && (
            <LineChoiceSelect
              line={device}
              devices={devices}
              rooms={rooms}
              value={choiceOf({
                ...device,
                role,
                measures: {
                  ...device.measures,
                  device_id: measuresDevice,
                  room_id: measuresRoom,
                },
              })}
              busy={busy("role") || busy("measures_device_id")}
              onChange={(choice) => {
                // One grid for the whole home: the one that was fills its gaps from now on.
                const was = devices.find(
                  (d) => d.id !== device.id && d.role === "grid"
                )
                save.mutate(inputOf(choice), {
                  onSuccess: () => {
                    if (choice === "grid" && was)
                      toast.info(
                        t("« {name} » passe en relève du réseau", {
                          name: was.name,
                        })
                      )
                  },
                })
              }}
            />
          )}
          {(role === "consumption" ||
            // A charger counts as a consumption without being told.
            (role === null && isCharger(device))) && (
            <Input
              value={labelDraft ?? device.measures.label ?? ""}
              aria-label={t("Libellé dans Énergie")}
              title={t("Libellé dans Énergie")}
              // What the energy page shows without a label.
              placeholder={
                (measuresDevice
                  ? devices.find((d) => d.id === measuresDevice)?.name
                  : measuresRoom
                    ? rooms.find((r) => r.id === measuresRoom)?.name
                    : undefined) ?? device.name
              }
              className="w-48"
              maxLength={60}
              onChange={(e) => setLabelDraft(e.target.value)}
              onBlur={() => {
                if (
                  labelDraft !== null &&
                  labelDraft.trim() !== (device.measures.label ?? "")
                )
                  save.mutate({ energy_label: labelDraft.trim() || null })
                setLabelDraft(null)
              }}
            />
          )}
        </div>
      )}
      {/* The Internet connection is nowhere in the house; a room it was given can be taken back. */}
      {!measuresEnergy && !(isInternet(device) && device.room_id === null) && (
        <RoomSelect
          deviceId={device.id}
          roomId={device.room_id}
          className="w-48"
        />
      )}
    </div>
  )
}

/** Where a charger shows on the energy page: by itself, or through the line of a meter. */
function chargerStatusLine(
  device: DeviceView,
  devices: DeviceView[]
): { shown: boolean; text: string; note?: string } | null {
  if (!isCharger(device) || device.role !== null) return null
  const by = devices.find(
    (d) =>
      d.id !== device.id &&
      d.role === "consumption" &&
      d.measures.device_id === device.id
  )
  return {
    shown: true,
    text: by
      ? t("Dans Énergie, par la ligne « {name} »", { name: by.name })
      : t("Dans Énergie, case « {name} »", {
          name: device.measures.label ?? device.name,
        }),
  }
}

/** « Que mesure cette ligne ? »: one answer, grouped by what it means for the home. */
function LineChoiceSelect({
  line,
  devices,
  rooms,
  value,
  busy,
  onChange,
}: {
  line: DeviceView
  devices: DeviceView[]
  rooms: Room[]
  value: LineChoice
  busy: boolean
  onChange: (choice: LineChoice) => void
}) {
  const suggested = suggestion(line, devices)
  const targets = measurable(line, devices).filter(
    (d) => d.id !== suggested?.id
  )
  const inverters = devices.filter((d) => d.id !== line.id && isInverter(d))
  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger
        className="w-72"
        aria-label={t("Que mesure cette ligne ?")}
      >
        {busy && <Loader2 className="animate-spin text-muted-foreground" />}
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {suggested && (
          <SelectGroup>
            <SelectLabel>{t("Suggestion : même nom")}</SelectLabel>
            <SelectItem value={`d:${suggested.id}`}>
              {t("Un appareil : {name}", { name: suggested.name })}
            </SelectItem>
          </SelectGroup>
        )}
        <SelectGroup>
          <SelectLabel>{t("Ce que la maison consomme")}</SelectLabel>
          <SelectItem value="other">
            {t("Autre chose (sous son nom)")}
          </SelectItem>
          {targets.map((d) => (
            <SelectItem key={d.id} value={`d:${d.id}`}>
              {t("Un appareil : {name}", { name: d.name })}
            </SelectItem>
          ))}
          {rooms.map((r) => (
            <SelectItem key={`r${r.id}`} value={`r:${r.id}`}>
              {t("Une pièce : {name}", { name: r.name })}
            </SelectItem>
          ))}
        </SelectGroup>
        <SelectGroup>
          <SelectLabel>{t("D'où vient l'électricité")}</SelectLabel>
          <SelectItem value="grid">{t("L'arrivée du réseau")}</SelectItem>
          {/* Set by Breezone once Linky is linked; shown only while it is so. */}
          {value === "grid_backup" && (
            <SelectItem value="grid_backup">
              {t("L'arrivée du réseau, en relève")}
            </SelectItem>
          )}
          <SelectItem value="solar">{t("La production solaire")}</SelectItem>
          {inverters.map((d) => (
            <SelectItem key={d.id} value={`solar:${d.id}`}>
              {t("La production de {name}", { name: d.name })}
            </SelectItem>
          ))}
          <SelectItem value="battery">{t("Une batterie")}</SelectItem>
        </SelectGroup>
        <SelectGroup>
          <SelectLabel>{t("Sinon")}</SelectLabel>
          <SelectItem value="none">
            {t("Ne pas l'afficher dans Énergie")}
          </SelectItem>
        </SelectGroup>
      </SelectContent>
    </Select>
  )
}

/** The Renson API key: it unlocks the measures of each room, and the unit keeps it. */
function RensonKey({
  sourceId,
  unlocked,
}: {
  sourceId: number
  unlocked: boolean
}) {
  const qc = useQueryClient()
  const [key, setKey] = useState("")
  const unlock = useMutation({
    mutationFn: () => api.unlockSource(sourceId, key.trim()),
    onSuccess: (r) => {
      if (r.accepted) {
        toast.success(t("Clé acceptée : les mesures des pièces arrivent"))
        setKey("")
        qc.invalidateQueries({ queryKey: ["devices"] })
      } else
        toast.error(t("La Healthbox refuse cette clé (expirée ou fausse ?)"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
        <div className="grid gap-1.5">
          <CardTitle>{t("Mesures des pièces")}</CardTitle>
          <CardDescription>
            {unlocked
              ? t(
                  "La clé API est active : l'humidité, le CO₂, les COV et la température de chaque pièce sont lus."
                )
              : t(
                  "Sans clé, la Healthbox donne les débits et la qualité de l'air globale. Renson fournit gratuitement, sur demande à son support, une clé API qui ajoute l'humidité, le CO₂, les COV et la température de chaque pièce."
                )}
          </CardDescription>
        </div>
        {unlocked && <Badge variant="secondary">{t("Clé active")}</Badge>}
      </CardHeader>
      {!unlocked && (
        <CardContent>
          <form
            className="flex flex-wrap gap-2"
            onSubmit={(e) => {
              e.preventDefault()
              if (key.trim()) unlock.mutate()
            }}
          >
            <Input
              className="min-w-56 flex-1 font-mono"
              value={key}
              maxLength={200}
              autoComplete="off"
              spellCheck={false}
              placeholder={t("Clé API Renson")}
              aria-label={t("Clé API Renson")}
              onChange={(e) => setKey(e.target.value)}
            />
            <Button type="submit" disabled={!key.trim() || unlock.isPending}>
              {unlock.isPending ? (
                <Loader2 className="animate-spin" />
              ) : (
                <KeyRound />
              )}
              {t("Activer")}
            </Button>
          </form>
          <p className="mt-2 text-xs text-muted-foreground">
            {t(
              "La clé est donnée à la Healthbox, qui la garde : Breezone ne l'enregistre pas."
            )}
          </p>
        </CardContent>
      )}
    </Card>
  )
}

/** What each driver reads and writes, and how it is reached (Settings › Modules › detail). */
const DRIVER: Record<
  string,
  {
    icon: typeof Zap
    tone: string
    connection: string
    every: string
    reads: string
    writes: string
    note?: string
  }
> = {
  shelly: {
    icon: Zap,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API RPC locale du Shelly : aucun compte Shelly Cloud nécessaire"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "puissance, tension, intensité, énergie consommée et injectée de chaque voie ; état des relais"
    ),
    writes: t("marche et arrêt des relais ; mode des radiateurs à fil pilote"),
    note: t(
      "Des relais câblés sur le fil pilote de radiateurs avec des diodes deviennent des radiateurs (case « fil pilote » de la source) : les relais 1 et 2 pilotent un radiateur, le premier pour l'alternance négative (Hors-gel), le second pour la positive (Arrêt). Un relais seul donne Confort et Hors-gel."
    ),
  },
  trydan: {
    icon: PlugZap,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API HTTP locale de la borne : aucun compte ni réglage dans V2C Cloud"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "état, véhicule branché, puissance, énergie et durée de la session, intensité, pause, verrou"
    ),
    writes: t(
      "intensité (6 à 32 A), lancement et arrêt de la charge, verrou, mode dynamique"
    ),
    note: t(
      "L'API locale de la Trydan n'a pas de mot de passe : tout appareil du réseau local peut la piloter. Réservez-lui une adresse IP fixe (bail DHCP) ; si elle change, « Rechercher » retrouve la borne."
    ),
  },
  ambiance: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Aucun matériel nécessaire : la table joue sur cet appareil (le navigateur) ou sur les enceintes des autres modules (Sonos…)"
    ),
    every: t("toutes les 3 s"),
    reads: t(
      "ce que joue chaque platine (par la première de ses enceintes), ses enceintes, le crossfader et le volume général"
    ),
    writes: t(
      "lecture, volume et favori de chaque platine, regroupement de ses enceintes, crossfader avec ou sans fondu, noms et couleurs des pads"
    ),
    note: t(
      "Ajoutez la table : la page « Ambiance » apparaît dans le menu, même sans enceinte. Chaque platine y reçoit ses enceintes, ou joue sur cet appareil. Les pads sont des boutons que les automatisations écoutent."
    ),
  },
  sonos: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale des enceintes (port 1400), par l'une d'elles : sans compte Sonos"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "lecture en cours (titre, artiste, radio, télévision), volume, son coupé, favoris, groupes et enceintes de chaque pièce"
    ),
    writes: t(
      "lecture et pause, morceau suivant ou précédent, volume, son coupé, favori à jouer, regroupement des enceintes, nom des pièces, enceintes séparées ou rattachées"
    ),
    note: t(
      "Une seule source pour tout le réseau Sonos : les enceintes arrière, le caisson et la seconde enceinte d'une paire stéréo font partie de leur pièce. Séparez-les ou rattachez-les depuis les appareils ci-dessus ; le nom donné à un appareil devient celui de sa pièce Sonos. Les favoris se gèrent dans l'application Sonos."
    ),
  },
  hue: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API locale du pont Hue : ajouté avec son bouton, sans compte Philips Hue"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "état, intensité, température de blanc et couleur de chaque lumière, et si elle répond"
    ),
    writes: t("marche et arrêt, intensité, température de blanc et couleur"),
    note: t(
      "Les lampes, pièces et scènes restent gérées par l'application Hue : Breezone les lit et les pilote, sans rien y changer."
    ),
  },
  overkiz: {
    icon: Blinds,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de la box (port 8443) : jeton créé dans l'application Energeasy Connect, ou une seule fois depuis le compte Somfy pour une TaHoma ; ensuite sans cloud"
    ),
    every: t("toutes les 3 s, par les changements que la box signale"),
    reads: t(
      "position des volets, stores bannes, portails et portes de garage, marche et arrêt des lumières (et leur intensité) et des prises, appareils injoignables"
    ),
    writes: t(
      "position et arrêt des volets, stores bannes, portails et portes de garage, marche, arrêt et intensité des lumières, marche et arrêt des prises"
    ),
    note: t(
      "TaHoma, TaHoma Switch, Connexoon : activez le mode développeur de la box sur somfy.com, puis donnez l'e-mail et le mot de passe du compte Somfy ; Breezone crée le jeton local une fois. Energeasy Connect : le jeton se crée dans l'application, Réglages › Ma maison › Maintenance › la box › API locale (box V2, V3 et Rail DIN ; la première box n'en a pas). Les appareils RTS, qui ne disent pas leur position, et les scénarios restent dans l'application."
    ),
  },
  renson: {
    icon: Fan,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de la Healthbox : aucun compte Renson nécessaire"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "débit d'air de la maison et de chaque bouche, profil, boost en cours, qualité de l'air et pièce la plus en demande ; avec la clé API : humidité, CO₂, COV et température de chaque pièce"
    ),
    writes: t(
      "boost d'une pièce ou de toute la maison, profil de chaque pièce"
    ),
    note: t(
      "Les bouches, pièces et profils restent réglés dans l'application Renson : Breezone les lit et lance les boosts, sans rien changer d'autre."
    ),
  },
  homekit: {
    icon: Blinds,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "HomeKit en local : appairé avec le code de l'accessoire, sans Apple Maison ni compte"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "position et mouvement des volets et fenêtres, état des prises, interrupteurs et lumières, appuis sur les boutons des télécommandes"
    ),
    writes: t(
      "ouverture et arrêt des volets, marche et arrêt des prises et lumières"
    ),
    note: t(
      "Ce que font les boutons des télécommandes se règle dans l'application du fabricant (Legrand…) : Breezone montre les appuis, sans rien déclencher de son côté. Retirer ce module supprime l'appairage de Breezone sur l'accessoire, et rien d'autre : ce que l'application du fabricant a configuré ne change pas."
    ),
  },
  hoymiles: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Protocole local de la clé Wi-Fi (port 10081) : aucun compte S-Miles Cloud nécessaire"
    ),
    every: t("toutes les 30 s (la clé supporte mal les relevés fréquents)"),
    reads: t(
      "puissance, tension, fréquence, température et production de chaque micro-onduleur ; puissance et production de chaque panneau"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Les clés au micrologiciel récent chiffrent leurs messages : Breezone lit la clé de chiffrement qu'elles donnent et déchiffre, sans réglage."
    ),
  },
  deye: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Protocole local du boîtier Wi-Fi intégré (Solarman, port 8899) : aucun compte Solarman ou Deye Cloud nécessaire"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "puissance, tension, intensité, fréquence, température et production du micro-onduleur ; puissance et production de chaque entrée"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Le numéro de série du boîtier Wi-Fi est lu sur sa page web (identifiant admin). Si le boîtier ferme le port 8899, Breezone lit sa page web : puissance et production seulement, sans les panneaux. Le boîtier s'éteint la nuit avec les panneaux."
    ),
  },
  hoben: {
    icon: Flame,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Service MyHoben, par l'identifiant du poêle (menu Wi-Fi) : le poêle n'a pas d'accès local"
    ),
    every: t("toutes les minutes"),
    reads: t(
      "température de la pièce, consigne, état, puissance, température des fumées, défaut, mode et ventilation"
    ),
    writes: t(
      "consigne, pour la durée réglée (comme la dérogation de l'application)"
    ),
    note: t(
      "Poêles Hoben et Fondis Modbox Granulés. La marche et l'arrêt restent dans l'application MyHoben pour l'instant. Si MyHoben demande un code d'autorisation, saisissez-le dans les réglages du poêle."
    ),
  },
  netatmo: {
    icon: Cloud,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Cloud de Netatmo, par le compte lié : en complément du local"
    ),
    every: t("toutes les minutes (le cloud limite les appels)"),
    reads: t(
      "chauffage par pièce, station météo, caméras, détecteurs, lignes de l'Écocompteur, et ce que le local n'a pas : volets, prises, lumières absents de HomeKit"
    ),
    writes: t(
      "consigne par pièce, mode du chauffage (planning, absent, hors-gel) et planning de la maison, radiateurs à fil pilote, position et arrêt des volets, marche et arrêt, intensité"
    ),
    note: t(
      "Un appareil déjà présent en local (même nom et même type, par HomeKit) n'est pas ajouté une seconde fois : il reste piloté en local, et passe par le cloud seulement pour ce que le local ne sait pas faire (arrêter un volet Legrand en cours de route) ou quand le local ne répond plus."
    ),
  },
  anker_cloud: {
    icon: BatteryMedium,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Cloud d'Anker, par le compte lié : la SolarBank n'a pas d'accès local"
    ),
    every: t("toutes les minutes"),
    reads: t(
      "charge de la batterie, puissance de charge ou de décharge, puissance des panneaux reliés et puissance envoyée à la maison"
    ),
    writes: t("rien pour l'instant"),
    note: t(
      "L'API est celle de l'application Anker, sans documentation d'Anker : elle peut changer sans prévenir. Le cloud met à jour une SolarBank 2 toutes les quelques minutes."
    ),
  },
  alexa: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t("Cloud d'Amazon, par le compte lié, comme l'appli Alexa"),
    every: t("chaque minute"),
    reads: t(
      "lecture en cours, volume, Ne pas déranger ; température, luminosité et mouvement selon le modèle"
    ),
    writes: t(
      "annonces vocales, demandes à Alexa, lecture, volume, Ne pas déranger"
    ),
    note: t(
      "Une annonce se choisit pour chaque enceinte, dans un automatisme, une scène ou sur sa carte. « Demander à l'assistant » fait ce que feraient les mêmes mots dits à voix haute."
    ),
  },
  blink: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t("Cloud de Blink, par le compte lié, comme l'appli Blink"),
    every: t("sonnerie et mouvement en temps réel, le reste chaque minute"),
    reads: t(
      "caméras et sonnettes : sonnerie, mouvement, dernière image, batterie faible, température ; armement des systèmes"
    ),
    writes: t(
      "armement, détection de mouvement, photo à la demande, projecteur, sirène (30 s)"
    ),
    note: t(
      "Blink ne surveille les mouvements que si le système est armé. Un coup de sonnette est un appui de bouton : il peut déclencher un automatisme. Pas de vidéo en direct."
    ),
  },
  ring: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t("Cloud de Ring, par le compte lié, comme l'appli Ring"),
    every: t("sonnerie et mouvement en temps réel, le reste chaque minute"),
    reads: t(
      "sonnettes, caméras et interphones : sonnerie, mouvement, image, vidéo en direct, batterie, projecteur, sirène ; alarme Ring et ses détecteurs, éclairage extérieur"
    ),
    writes: t(
      "projecteur, sirène, détection de mouvement, volume du carillon, ouverture de la porte (interphone) ; mode de l'alarme, serrures, lampes et prises"
    ),
    note: t(
      "Un coup de sonnette est un appui de bouton : il peut déclencher un automatisme. Pas de vidéo en direct quand le chiffrement de bout en bout est activé dans l'appli Ring. L'image d'une caméra sur batterie est celle de son dernier événement. L'alarme ne s'active pas quand une porte est ouverte, et Breezone n'appelle jamais les secours."
    ),
  },
  ezviz: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Cloud d'EZVIZ, par le compte lié, comme l'application EZVIZ"
    ),
    every: t("toutes les 8 s (pour les coups de sonnette)"),
    reads: t(
      "caméras et sonnettes : en ligne, dernier événement (mouvement, personne, appel) et son image"
    ),
    writes: t("rien pour l'instant"),
    note: t(
      "Un coup de sonnette est un appui de bouton : il peut déclencher un automatisme. Les images chiffrées par EZVIZ se lisent avec le code de vérification des caméras (sur leur étiquette), donné dans le compte."
    ),
  },
  esphome: {
    icon: Cpu,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API native d'ESPHome (port 6053), chiffrée avec la clé de l'appareil : une connexion gardée ouverte, l'appareil envoie chaque changement"
    ),
    every: t("en direct"),
    reads: t(
      "interrupteurs, lumières, volets, puissances, et température, humidité, pression, CO₂ et luminosité"
    ),
    writes: t(
      "marche et arrêt, intensité, température de blanc et couleur des lumières, position et arrêt des volets"
    ),
    note: t(
      "La clé est celle de la section « api: encryption: key » de la configuration ESPHome de l'appareil. Un appareil sans chiffrement s'ajoute sans clé."
    ),
  },
  bluetooth: {
    icon: Bluetooth,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "capteurs Bluetooth (Shelly BLU, Xiaomi Mijia, Govee, Inkbird, ThermoPro, format BTHome), entendus par un relais du réseau local : un ESP32 sous ESPHome ou un Shelly"
    ),
    every: t("en direct"),
    reads: t(
      "température, humidité, ouverture, mouvement, présence, fuite, fumée, boutons, puissance, humidité du sol, sondes de cuisson, poids et autres mesures"
    ),
    writes: t("rien : ces capteurs ne se commandent pas"),
    note: t(
      "ESPHome : ajoutez « bluetooth_proxy: » à la configuration de l'ESP32. Shelly (2e génération ou plus) : activez son Bluetooth, Breezone y met un petit script. Un capteur chiffré s'affiche avec son adresse, pour donner sa clé ici. Celle d'un capteur Xiaomi vient du compte Xiaomi, une fois relié."
    ),
  },
  tasmota: {
    icon: ToggleRight,
    tone: "bg-warning/15 text-warning",
    connection: t("API HTTP locale de Tasmota : aucun compte nécessaire"),
    every: t("toutes les 10 s"),
    reads: t(
      "état des relais et des lumières, puissance, tension, intensité et énergie, capteurs de température, humidité, pression, CO₂ et luminosité"
    ),
    writes: t(
      "marche et arrêt des relais, intensité, température de blanc et couleur des lumières"
    ),
  },
  mqtt: {
    icon: Cpu,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Broker MQTT du réseau local, ou celui de Breezone : les appareils s'annoncent eux-mêmes (découverte MQTT standard)"
    ),
    every: t("en direct"),
    reads: t(
      "prises, lumières, volets, thermostats, ventilateurs, serrures, capteurs et télécommandes annoncés sur le broker"
    ),
    writes: t(
      "marche et arrêt, intensité et couleur, position des volets, consigne et mode, vitesse des ventilateurs, verrouillage"
    ),
    note: t(
      "Les appareils Zigbee2MQTT, ESPHome, Tasmota et Shelly sont laissés à leur propre module, sauf si la case du module MQTT est cochée."
    ),
  },
  tuya: {
    icon: Cloud,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Cloud de Tuya pour la liste et les clés (projet gratuit de platform.tuya.com lié au compte Smart Life ou Tuya), puis le réseau local pour chaque appareil qui s'y annonce"
    ),
    every: t("en direct sur le réseau local, toutes les minutes par le cloud"),
    reads: t(
      "prises et multiprises avec leur puissance, lumières, volets, thermostats, climatiseurs, ventilateurs et capteurs"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc et couleur, position et arrêt des volets, consigne et mode, vitesse des ventilateurs"
    ),
    note: t(
      "Sur platform.tuya.com : créez un projet cloud (Smart Home, même centre de données que votre compte), notez l'Access ID et l'Access Secret, puis liez le compte de l'application (Devices › Link App Account) et copiez son UID. Les codes qu'un appareil envoie sans correspondance dans Breezone apparaissent dans le diagnostic du module."
    ),
  },
  sonoff: {
    icon: Plug,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Votre compte eWeLink pour la liste et les clés (application gratuite de dev.ewelink.cc), puis le réseau local pour chaque appareil qui s'y annonce"
    ),
    every: t("en direct sur le réseau local, toutes les minutes par le cloud"),
    reads: t(
      "relais, prises et interrupteurs (chaque voie) avec leur puissance, variateur D1, capteur d'ouverture DW2, température et humidité des TH"
    ),
    writes: t("marche et arrêt de chaque voie, intensité du variateur"),
    note: t(
      "Sur dev.ewelink.cc : connectez-vous avec votre compte eWeLink, créez une application (gratuite) et notez son App ID et son App Secret. Breezone se connecte avec l'e-mail et le mot de passe du compte pour connaître les appareils et leurs clés, puis pilote directement ceux qu'il entend sur le réseau local : le conteneur doit être sur le réseau de l'hôte."
    ),
  },
  electricity_maps: {
    icon: Gauge,
    tone: "bg-success/15 text-success",
    connection: t(
      "Service en ligne Electricity Maps, avec votre clé d'API personnelle (gratuite)"
    ),
    every: t("toutes les 15 min"),
    reads: t(
      "intensité carbone de l'électricité du réseau, part bas carbone et part renouvelable"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Sur electricitymaps.com, créez un compte gratuit et copiez votre clé d'API. Laissez la zone vide pour celle de la maison, ou donnez-la (FR, BE, DE…). Les mesures servent dans les automatismes : lancer un appareil quand le réseau est peu carboné."
    ),
  },
  smlight: {
    icon: Cpu,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de l'adaptateur (Ethernet ou Wi-Fi), sans compte ; l'utilisateur et le mot de passe de son interface web s'il en demande"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "température de chaque radio et du processeur, rôle de chaque radio (coordinateur Zigbee, routeur, Thread, Z-Wave), pile Zigbee ou Thread connectée, réseau Thread de son routeur de bordure (nom, canal, état), Ethernet ou Wi-Fi, micrologiciels"
    ),
    writes: t(
      "redémarrer l'adaptateur ou une radio, éteindre les voyants, mode nuit des voyants"
    ),
    note: t(
      "Le module ne remplace pas Zigbee2MQTT ni le serveur Matter : il surveille l'adaptateur qu'ils utilisent. Un micrologiciel antérieur à 2.0 est à mettre à jour depuis l'interface web de l'adaptateur."
    ),
  },
  ecowitt: {
    icon: CloudSun,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale de la passerelle ou de la console (HTTP), sans compte"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "température, humidité et pression extérieures et intérieures, point de rosée, ressenti, vent et rafales, direction du vent, pluie, rayonnement solaire, indice UV ; capteurs de pièce, humidité du sol, particules fines, CO₂, fuites et foudre reçus par la passerelle"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Passerelles GW1100, GW1200, GW2000, GW3000 et consoles récentes. Les valeurs sont converties en °C, hPa, km/h et mm, quelles que soient les unités choisies sur la passerelle. L'ancienne GW1000 n'a pas cette API."
    ),
  },
  nut: {
    icon: BatteryMedium,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Serveur NUT du réseau local (un NAS, un Raspberry Pi), sans compte ; un utilisateur du serveur pour les commandes"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "charge de la batterie, autonomie, charge de sortie, puissance fournie, coupure de courant (sur batterie) et batterie à remplacer"
    ),
    writes: t(
      "couper le bip, tester la batterie, prises pilotables de l'onduleur (avec un utilisateur)"
    ),
    note: t(
      "Activez le serveur réseau NUT de l'appareil où l'onduleur est branché et autorisez l'adresse de Breezone. La lecture ne demande pas d'utilisateur ; pour les commandes, donnez un utilisateur qui a le droit instcmds. La coupure de courant sert dans les automatismes : prévenir, éteindre des appareils."
    ),
  },
  network_presence: {
    icon: Wifi,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Réseau local : ping de l'adresse de l'appareil, sans compte et sans rien y installer"
    ),
    every: t("toutes les 15 s"),
    reads: t("présence sur le réseau, temps de réponse si demandé"),
    writes: t("rien : lecture seule"),
    note: t(
      "Réservez l'adresse de l'appareil dans la box, sinon elle peut changer. Sur un iPhone, réglez « Adresse Wi-Fi privée » sur « Fixe » pour votre réseau. Un téléphone en veille ne répond pas toujours : il n'est dit absent qu'après quelques minutes de silence. La présence sert dans les automatismes : partir, rentrer, prévenir si un NAS ne répond plus."
    ),
  },
  internet: {
    icon: Gauge,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Internet, sans compte : ping de Cloudflare et de Google, débit mesuré avec les serveurs de Cloudflare"
    ),
    every: t(
      "toutes les 30 s ; le débit à la demande ou toutes les heures choisies"
    ),
    reads: t(
      "connexion disponible ou coupée, temps de réponse, débit descendant et montant"
    ),
    writes: t("mesurer le débit maintenant"),
    note: t(
      "Une mesure de débit occupe la connexion une dizaine de secondes et transfère jusqu'à 250 Mo dans chaque sens : évitez de la répéter sur un forfait 4G ou 5G limité. Ces services voient l'adresse internet de la maison, comme tout site visité."
    ),
  },
  agenda: {
    icon: CalendarDays,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Adresse ICS ou webcal de l'agenda, ou compte CalDAV (iCloud, Nextcloud) ; l'adresse et le mot de passe sont gardés chiffrés"
    ),
    every: t(
      "tous les quarts d'heure ; le début et la fin d'un événement sont vus en 30 s"
    ),
    reads: t(
      "événement en cours et temps avant sa fin, prochain événement et temps avant son début, sur deux mois ; un agenda par mot suivi"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Pour partir avant un événement, prenez « Temps avant le prochain » sous 15 min. Deux événements qui se suivent sans pause comptent comme un seul. Le titre des événements est visible des comptes qui voient cet appareil : ne le partagez pas s'il est privé."
    ),
  },
  holidays: {
    icon: PartyPopper,
    tone: "bg-primary/15 text-primary",
    connection: t("Données ouvertes d'OpenHolidays, sans compte"),
    every: t("tous les trois jours ; le jour change à minuit"),
    reads: t(
      "jour férié, week-end et vacances scolaires, aujourd'hui et demain, et le nombre de jours avant les prochaines vacances"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Pour suivre une deuxième zone scolaire, ajoutez le module une deuxième fois. Les vacances scolaires manquent pour la Corse, une partie de l'outre-mer et l'Espagne ; leurs jours fériés y sont."
    ),
  },
  waste: {
    icon: Recycle,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Adresse envoyée au service public des adresses et à la collectivité, sans compte ; ou jours de collecte indiqués dans le module"
    ),
    every: t("une fois par jour"),
    reads: t(
      "prochaine collecte de chaque bac et temps avant elle, jour de collecte en cours ; un agenda pour toutes les collectes et un par bac"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Pour un rappel la veille à 19 h, prenez « Temps avant le prochain » sous 300 min : une collecte commence à minuit, ou à son heure quand elle a lieu l'après-midi ou le soir. Les reports des jours fériés sont suivis quand la collectivité les publie. Un calendrier ICS de votre collectivité s'ajoute avec le module Agendas."
    ),
  },
  homeconnect: {
    icon: WashingMachine,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API officielle de Home Connect, avec l'application du compte ; les changements arrivent en direct par son flux d'événements"
    ),
    every: t("en direct"),
    reads: t(
      "état et temps restant du programme, porte, marche et arrêt, température du four, programme en cours, fin de programme"
    ),
    writes: t("marche et arrêt, programme à lancer, arrêt du programme"),
    note: t(
      "Lave-linge, sèche-linge, lave-vaisselle, fours, hottes, réfrigérateurs et machines à café Bosch, Siemens, Neff, Gaggenau et Constructa. Pour lancer un programme, activez le démarrage à distance sur l'appareil. Home Connect limite à 1000 appels par jour : Breezone suit les appareils par leurs événements."
    ),
  },
  lg_thinq: {
    icon: WashingMachine,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API ThinQ Connect de LG, avec un jeton d'accès personnel du compte ThinQ"
    ),
    every: t("toutes les minutes"),
    reads: t(
      "climatiseurs, purificateurs, ventilateurs et déshumidificateurs ; programme et temps restant des lave-linge, sèche-linge, lave-vaisselle, fours et robots ; températures et portes des réfrigérateurs"
    ),
    writes: t(
      "marche et arrêt, mode et consigne des climatiseurs, vitesse et mode des purificateurs, ventilateurs et déshumidificateurs"
    ),
    note: t(
      "Sur connect-pat.lgthinq.com, connectez-vous avec le compte de l'application LG ThinQ, créez un jeton avec toutes les autorisations et collez-le ici. Les appareils que Breezone ne sait pas encore piloter sont listés dans le diagnostic du module."
    ),
  },
  webos: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale du téléviseur (port 3001) : ajouté en l'acceptant sur son écran, sans compte LG"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "allumé ou en veille, volume, son coupé, entrée, application, chaîne, listes des entrées et des applications"
    ),
    writes: t(
      "extinction, volume, son coupé, entrée, application à lancer, touches de la télécommande"
    ),
    note: t(
      "Le téléviseur éteint ne répond plus : il apparaît en veille, et Breezone le rallume par le réseau (Wake-on-LAN). Activez « LG Connect Apps » et « Allumer via le Wi-Fi » (ou « Mobile TV On ») dans les réglages réseau du téléviseur."
    ),
  },
  samsungtv: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale du téléviseur (ports 8001, 8002 et 9197) : ajouté en l'autorisant sur son écran, sans compte Samsung"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "allumé ou en veille, volume, son coupé, application en cours, liste des applications"
    ),
    writes: t(
      "extinction, volume, son coupé, entrée HDMI, application à lancer, touches de la télécommande"
    ),
    note: t(
      "Le téléviseur ne dit pas quelle entrée il affiche. Breezone le rallume par le réseau (Wake-on-LAN) : activez « Allumer avec le mobile » dans ses réglages réseau. Si la demande d'autorisation n'apparaît pas ou revient à chaque fois : Réglages › Général › Gestionnaire de périphériques externes › Gestionnaire de connexion des périphériques, « Notification d'accès » sur « Première fois seulement »."
    ),
  },
  androidtv: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Service de télécommande d'Android TV (ports 6466 et 6467, comme l'application Google TV) : appairé avec le code affiché sur le téléviseur, sans compte Google"
    ),
    every: t("toutes les 5 s"),
    reads: t("allumé ou en veille, volume, son coupé, application en cours"),
    writes: t(
      "marche et arrêt, volume, son coupé, application à lancer, touches de la télécommande"
    ),
    note: t(
      "Le téléviseur ne dit pas quelle entrée il affiche, ni la liste de ses applications : Breezone propose les plus courantes. En veille profonde il n'est plus joignable : pour le rallumer depuis Breezone, gardez son service réseau actif en veille (TCL : Réglages › Système › Alimentation › « Service sans écran »)."
    ),
  },
  appletv: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Lien « Companion » de l'Apple TV (celui de la télécommande de l'iPhone), sur le réseau local : appairée avec le code à 4 chiffres qu'elle affiche, sans compte Apple"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "allumée ou en veille, volume (téléviseur ou ampli en HDMI-CEC), applications installées"
    ),
    writes: t(
      "allumage et mise en veille, volume, application à ouvrir, touches de la télécommande"
    ),
    note: t(
      "Lancez la recherche réseau : l'Apple TV affiche un code à saisir. Si elle n'est pas proposée, autorisez l'accès à tout le monde sur le réseau (Réglages › AirPlay et HomeKit). Ce qui est en cours de lecture n'est pas encore lu."
    ),
  },
  wiz: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("API locale des appareils WiZ (UDP) : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité, blanc et couleur des ampoules, scène en cours, puissance des prises, vitesse et sens des ventilateurs"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc, couleur et scène, vitesse et sens des ventilateurs"
    ),
    note: t(
      "Les ampoules Philips Smart Wi-Fi et les autres marques équipées de WiZ fonctionnent aussi. Donnez une adresse fixe à l'appareil dans la box."
    ),
  },
  homewizard: {
    icon: Gauge,
    tone: "bg-success/15 text-success",
    connection: t(
      "API locale de HomeWizard Energy : à activer dans l'application, sans compte"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "puissance par phase, énergie importée et exportée, gaz et eau du compteur communicant, consommation d'eau, état de l'Energy Socket"
    ),
    writes: t("marche et arrêt de l'Energy Socket"),
    note: t(
      "Dans l'application HomeWizard Energy : Réglages › Compteurs › le compteur › API locale."
    ),
  },
  google_cast: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Protocole local Google Cast (port 8009), sans compte : une source par appareil ou par groupe d'enceintes"
    ),
    every: t("dès qu'un état change, au plus tard toutes les 10 s"),
    reads: t(
      "lecture ou pause, volume, son coupé, titre, artiste, album, pochette, application, position"
    ),
    writes: t(
      "lecture et pause, volume, son coupé, morceau suivant et précédent, position, jouer un fichier"
    ),
    note: t(
      "Un Chromecast branché en HDMI laisse souvent le volume au téléviseur : il ne se règle alors pas d'ici. Suivant et précédent dépendent de l'application qui joue."
    ),
  },
  heos: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Protocole local HEOS (port 1255), sans compte : un seul appareil donne toutes les enceintes HEOS de la maison"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "lecture ou pause, volume, son coupé, titre, artiste, album ou station, source, enceintes qui jouent ensemble, favoris HEOS"
    ),
    writes: t(
      "lecture et pause, volume, son coupé, morceau suivant et précédent, jouer un favori, jouer avec une autre enceinte ou seule"
    ),
    note: t(
      "Les favoris viennent du compte HEOS connecté dans l'application HEOS. Un ampli Denon ou Marantz avec HEOS apparaît aussi dans le module Denon · Marantz, pour sa marche, son entrée et sa télécommande."
    ),
  },
  denonavr: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale de l'ampli-tuner : sans compte"),
    every: t("toutes les 5 s"),
    reads: t(
      "marche ou veille, volume, son coupé, entrée en cours et entrées utilisées (avec leurs noms)"
    ),
    writes: t("marche et veille, volume, son coupé, entrée"),
    note: t(
      "Zone principale seulement. L'ampli apparaît avec les téléviseurs, avec sa télécommande."
    ),
  },
  firetv: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Télécommande du Fire TV (port 8080, comme l'application Fire TV d'Amazon) : appairé avec le code à 4 chiffres affiché sur le téléviseur, sans compte Amazon"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "allumé ou en veille, applications installées ; avec le débogage ADB : application en cours et lecture"
    ),
    writes: t(
      "allumage et mise en veille, application à lancer, touches de la télécommande"
    ),
    note: t(
      "Pour un état sûr, l'application en cours et les touches de volume, activez le débogage ADB (Paramètres › Ma Fire TV › Options pour les développeurs), puis répondez « Toujours autoriser » à la question affichée une seule fois sur le téléviseur. Sans lui, un Fire TV allumé avec sa télécommande peut rester affiché en veille."
    ),
  },
  roku: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale du Roku (ECP, port 8060) : sans compte"),
    every: t("toutes les 5 s"),
    reads: t(
      "allumé ou en veille (téléviseurs), chaîne ou entrée en cours, listes des chaînes et des entrées"
    ),
    writes: t(
      "allumage et extinction des téléviseurs, chaîne à lancer, entrée, touches de la télécommande"
    ),
    note: t(
      "Si le Roku refuse : Paramètres › Système › Paramètres système avancés › Contrôle par les applications mobiles › Accès réseau : Par défaut. Le volume se règle par les touches."
    ),
  },
  yeelight: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API locale Yeelight (« Contrôle LAN » à activer dans l'application) : sans compte"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité, blanc et couleur, lumière d'ambiance des plafonniers"
    ),
    writes: t("marche et arrêt, intensité, blanc et couleur"),
    note: t(
      "Dans l'application Yeelight : l'appareil › Réglages › Contrôle LAN. Donnez-lui une adresse fixe dans la box."
    ),
  },
  fronius: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Solar API locale de l'onduleur ou du Datamanager : aucun compte Solar.web nécessaire"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "puissance et production de chaque onduleur, puissance échangée avec le réseau, charge et puissance de la batterie"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Sur un GEN24 ou un Tauro, la Solar API doit être activée dans l'interface web de l'onduleur (Communication › Solar API)."
    ),
  },
  enphase: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Passerelle IQ Gateway (Envoy) sur le réseau local ; à partir du micrologiciel 7, avec le jeton que le compte Enlighten donne une fois"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "production, puissance de chaque micro-onduleur, puissance et énergie échangées avec le réseau, consommation, charge et puissance des batteries IQ"
    ),
    writes: t("réserve de secours des batteries"),
    note: t(
      "Un compte avec double authentification ne peut pas donner de jeton à Breezone : collez un jeton obtenu sur entrez.enphaseenergy.com. Le réseau et la consommation demandent les pinces de mesure de la passerelle Metered."
    ),
  },
  sunspec: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Modbus TCP sur le réseau local (port 502), registres SunSpec : aucun compte"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "production et énergie de l'onduleur, chaque entrée de panneaux, puissance et énergies du compteur, charge et puissance de la batterie"
    ),
    writes: t("réserve de la batterie"),
    note: t(
      "Activez Modbus TCP (SunSpec) dans l'onduleur : Fronius › Communication › Modbus, SolarEdge par SetApp, SMA par son interface (numéro d'esclave 126). Le compteur Fronius répond sur le numéro 200."
    ),
  },
  lifx: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Protocole local LIFX (UDP 56700) : sans compte LIFX"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité, blanc et couleur des lumières, état des relais des interrupteurs"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc et couleur avec fondu, relais des interrupteurs"
    ),
    note: t(
      "Rubans, Beam et Tile prennent une seule couleur pour toute leur longueur."
    ),
  },
  twinkly: {
    icon: Sparkles,
    tone: "bg-warning/15 text-warning",
    connection: t("API locale des lumières Twinkly : sans compte"),
    every: t("toutes les 15 s"),
    reads: t(
      "marche et arrêt, intensité, couleur, effet en cours parmi ceux enregistrés"
    ),
    writes: t(
      "marche et arrêt, intensité, une couleur pour toute la guirlande, effet enregistré"
    ),
    note: t(
      "Les effets se créent et s'enregistrent dans l'application Twinkly ; Breezone les rejoue."
    ),
  },
  nanoleaf: {
    icon: Hexagon,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API locale du contrôleur (port 16021) : appairage par le bouton marche, sans compte"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "marche et arrêt, intensité, blanc, couleur, effet en cours parmi ceux enregistrés"
    ),
    writes: t(
      "marche et arrêt, intensité avec fondu, blanc, couleur, effet enregistré"
    ),
    note: t(
      "Pour l'ajouter : maintenir le bouton marche du contrôleur 5 à 7 secondes, puis cliquer sur « Ajouter » dans les 30 secondes."
    ),
  },
  tesla_wall_connector: {
    icon: PlugZap,
    tone: "bg-success/15 text-success",
    connection: t("API locale du Wall Connector (Wi-Fi) : sans compte Tesla"),
    every: t("toutes les 15 s"),
    reads: t(
      "puissance par phase, énergie totale, état de la charge, véhicule branché, énergie de la session"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "La charge se pilote depuis la voiture ou l'application Tesla : le Wall Connector ne la laisse pas piloter sur le réseau local."
    ),
  },
  musiccast: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale Yamaha Extended Control : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et veille, volume, sourdine, entrée et morceau en cours, zone par zone"
    ),
    writes: t(
      "marche et veille, volume, sourdine, entrée, lecture et pause, morceau suivant ou précédent"
    ),
    note: t(
      "Les noms d'entrées donnés dans l'application MusicCast sont repris."
    ),
  },
  daikin: {
    icon: AirVent,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale de l'adaptateur Wi-Fi BRP069 : sans compte"),
    every: t("toutes les 30 s"),
    reads: t(
      "marche, mode, consigne, température et humidité de la pièce, ventilation, compresseur en marche"
    ),
    writes: t("marche et arrêt, mode, consigne, ventilation"),
    note: t(
      "Les climatiseurs reliés à l'application Daikin Onecta (adaptateurs depuis 2021) n'ont plus d'API locale : ajoutez-les par le module Daikin Onecta."
    ),
  },
  daikin_onecta: {
    icon: AirVent,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API officielle de Daikin (cloud), avec une application gratuite de son portail développeur"
    ),
    every: t("environ toutes les 12 min"),
    reads: t(
      "marche, mode, consigne, température et humidité de la pièce, ventilation, température extérieure ; Altherma : température d'eau, eau chaude"
    ),
    writes: t(
      "marche et arrêt, mode, consigne, ventilation ; Altherma : température d'eau ou décalage de la loi d'eau, eau chaude"
    ),
    note: t(
      "Daikin accepte 200 requêtes par jour : Breezone répartit ses lectures et en garde pour vos ordres. Un réglage fait ici se voit tout de suite ; un réglage fait à la télécommande, à la lecture suivante."
    ),
  },
  magichome: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("API locale des appareils Magic Home (TCP) : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité, couleur, blancs chaud et froid, effet en cours, état des prises"
    ),
    writes: t(
      "marche et arrêt, intensité, couleur, température de blanc, effets intégrés"
    ),
    note: t(
      "Contrôleurs de rubans, ampoules et prises vendus avec l'appli Magic Home (LEDENET, Zengge, et beaucoup d'autres marques). Les rubans adressables et les ampoules les plus récentes ne sont pas encore pris en charge. Donnez une adresse fixe à l'appareil dans la box."
    ),
  },
  wemo: {
    icon: Plug,
    tone: "bg-success/15 text-success",
    connection: t("API locale des appareils WeMo (UPnP) : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt, intensité des variateurs, puissance et énergie de l'Insight"
    ),
    writes: t("marche et arrêt, intensité des variateurs"),
    note: t(
      "Prises, interrupteurs et variateurs Belkin WeMo déjà installés avec l'appli WeMo. Les cafetières, humidificateurs, détecteurs et le pont de lampes ne sont pas pris en charge."
    ),
  },
  bond: {
    icon: Fan,
    tone: "bg-cool/15 text-cool",
    connection: t("API locale du Bond Bridge, appairé après l'avoir rebranché"),
    every: t("toutes les 15 s"),
    reads: t(
      "marche, vitesse et sens des ventilateurs, lumières et leur intensité, ouverture des stores, marche des cheminées"
    ),
    writes: t(
      "marche, vitesse et sens des ventilateurs, lumières, ouverture et arrêt des stores, cheminées"
    ),
    note: t(
      "Les appareils doivent déjà être ajoutés dans l'appli Bond. Le Bridge suit les ordres qu'il envoie et ceux de la télécommande qu'il entend : un appareil commandé autrement peut être affiché à tort."
    ),
  },
  gree: {
    icon: AirVent,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale du module Wi-Fi Gree (UDP chiffré) : sans compte"
    ),
    every: t("toutes les 30 s"),
    reads: t("marche, mode, consigne, température de la pièce, ventilation"),
    writes: t("marche, mode, consigne, ventilation"),
    note: t(
      "Climatiseurs Gree et marques au même module Wi-Fi (Cooper & Hunter, Sinclair, Tosot, Ekokai…), déjà connectés au Wi-Fi avec l'appli Gree+ ou EWPE Smart. Donnez une adresse fixe à l'unité dans la box."
    ),
  },
  midea: {
    icon: AirVent,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Module Wi-Fi Midea sur le réseau local ; un compte n'est demandé qu'une fois, pour la clé des appareils récents"
    ),
    every: t("toutes les 30 s"),
    reads: t("marche, mode, consigne, température de la pièce, ventilation"),
    writes: t("marche, mode, consigne, ventilation"),
    note: t(
      "Climatiseurs déjà connectés au Wi-Fi avec l'appli MSmartHome ou NetHome Plus. Pour un appareil récent, donnez l'e-mail et le mot de passe de cette appli : Breezone demande la clé de l'appareil à Midea, la garde, puis le pilote sans cloud. Donnez une adresse fixe à l'unité dans la box."
    ),
  },
  mitsubishi_heavy: {
    icon: AirVent,
    tone: "bg-cool/15 text-cool",
    connection: t("Module Wi-Fi WF-RAC sur le réseau local, sans cloud"),
    every: t("toutes les 30 s"),
    reads: t(
      "marche, mode, consigne, températures de la pièce et de l'extérieur, ventilation"
    ),
    writes: t("marche, mode, consigne, ventilation"),
    note: t(
      "Climatiseurs déjà connectés au Wi-Fi avec l'appli Smart M-Air. L'appareil retient quatre clients au plus : Breezone en prend un. Donnez une adresse fixe à l'unité dans la box."
    ),
  },
  dyson: {
    icon: Fan,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Connexion directe à l'appareil (MQTT) sur le réseau local, avec la clé de son étiquette ou du compte Dyson"
    ),
    every: t("toutes les 20 s"),
    reads: t(
      "marche, vitesse, mode, oscillation, chauffage, qualité de l'air, température et humidité, selon le modèle"
    ),
    writes: t(
      "marche, vitesse, mode, oscillation, chauffage et réglages du modèle"
    ),
    note: t(
      "Appareils déjà connectés au Wi-Fi avec l'appli MyDyson. Reliez le compte Dyson dans Comptes et services, ou recopiez le nom et le mot de passe Wi-Fi de l'étiquette. Les aspirateurs ne sont pas pris en charge."
    ),
  },
  philips_air: {
    icon: Fan,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Protocole local de l'appli Air+ (CoAP, UDP 5683), sans compte"
    ),
    every: t("toutes les 20 s"),
    reads: t(
      "marche, vitesse, mode, oscillation, chauffage, qualité de l'air, température et humidité, selon le modèle"
    ),
    writes: t(
      "marche, vitesse, mode, oscillation, chauffage et réglages du modèle"
    ),
    note: t(
      "Appareils déjà connectés au Wi-Fi avec l'appli Air+. Donnez une adresse fixe à l'appareil dans la box."
    ),
  },
  tado: {
    icon: Flame,
    tone: "bg-warning/15 text-warning",
    connection: t("Compte tado° (cloud), relié par un code"),
    every: t(
      "environ toutes les 25 min ; toutes les minutes avec un abonnement tado°"
    ),
    reads: t(
      "marche, mode, consigne, température et humidité des pièces, demande de chauffage, eau chaude, présence"
    ),
    writes: t(
      "marche, mode, consigne, ventilation des climatiseurs, eau chaude, mode absent, retour aux plannings"
    ),
    note: t(
      "Sans abonnement, tado° accepte 100 requêtes par jour : Breezone répartit ses lectures et en garde pour vos ordres. Un réglage fait ici dure ce que vous avez choisi dans l'appli tado° pour chaque pièce. En local, un tado° V3+ s'ajoute aussi par HomeKit et un tado° X par Matter."
    ),
  },
  melcloud: {
    icon: Snowflake,
    tone: "bg-primary/15 text-primary",
    connection: t("Compte de l'appli MELCloud (cloud)"),
    every: t("toutes les 5 min"),
    reads: t(
      "marche, mode, consigne, température des pièces et vitesse de ventilation ; pompes à chaleur : zones, eau chaude, température extérieure"
    ),
    writes: t("marche, mode, consigne, vitesse de ventilation, eau chaude"),
    note: t(
      "Pour les appareils restés dans l'appli MELCloud, qui refuse des lectures plus fréquentes. Arrêter une pompe à chaleur l'arrête entièrement, eau chaude comprise : avec un ballon ou deux zones, un interrupteur à part s'en charge."
    ),
  },
  melcloud_home: {
    icon: Snowflake,
    tone: "bg-primary/15 text-primary",
    connection: t("Compte de l'appli MELCloud Home (cloud)"),
    every: t("toutes les minutes"),
    reads: t(
      "marche, mode, consigne, température des pièces et vitesse de ventilation ; pompes à chaleur : zones, eau chaude, température extérieure"
    ),
    writes: t("marche, mode, consigne, vitesse de ventilation, eau chaude"),
    note: t(
      "Pour les appareils de l'appli MELCloud Home. Arrêter une pompe à chaleur l'arrête entièrement, eau chaude comprise : avec un ballon ou deux zones, un interrupteur à part s'en charge."
    ),
  },
  panasonic: {
    icon: Snowflake,
    tone: "bg-primary/15 text-primary",
    connection: t("Compte de l'appli Comfort Cloud (cloud)"),
    every: t("toutes les 3 min"),
    reads: t(
      "marche, mode, consigne, vitesse de ventilation, températures de la pièce et de l'extérieur"
    ),
    writes: t("marche, mode, consigne, vitesse de ventilation"),
    note: t(
      "Quand Panasonic change ses conditions d'utilisation, acceptez-les dans l'appli Comfort Cloud. Les pompes à chaleur Aquarea ne sont pas prises en charge."
    ),
  },
  sensibo: {
    icon: Snowflake,
    tone: "bg-primary/15 text-primary",
    connection: t("API officielle de Sensibo, avec la clé du compte"),
    every: t("chaque minute"),
    reads: t(
      "marche, mode, consigne, vitesse de ventilation, température, humidité, mouvement, qualité de l'air"
    ),
    writes: t("marche, mode, consigne, vitesse de ventilation, Climate React"),
    note: t(
      "Sensibo commande le climatiseur en infrarouge, sans retour : si le climatiseur a été réglé autrement, l'état affiché peut être faux."
    ),
  },
  nest: {
    icon: Thermometer,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API officielle de Google (cloud), avec un projet à votre nom"
    ),
    every: t("chaque minute"),
    reads: t(
      "marche, mode, consigne, Eco, ventilateur, température et humidité de la pièce"
    ),
    writes: t("marche et arrêt, mode, consigne, Eco, ventilateur"),
    note: t(
      "Régler une consigne ou choisir un mode quitte le mode Eco. Les caméras et les sonnettes Nest ne sont pas prises en charge."
    ),
  },
  heatzy: {
    icon: Flame,
    tone: "bg-warning/15 text-warning",
    connection: t("Cloud de Heatzy, avec le compte de l'appli Heatzy"),
    every: t("toutes les minutes"),
    reads: t("mode de chaque radiateur, planning, température de la pièce"),
    writes: t("mode (Confort, Éco, Hors-gel, Arrêt…) et retour au planning"),
    note: t(
      "Boîtiers Heatzy Pilote et radiateurs Glow, Onyx, Shine, Bloom déjà installés avec l'appli Heatzy. Heatzy n'a pas d'interface locale : ses boîtiers passent par son cloud."
    ),
  },
  ecovacs: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t("Cloud d'Ecovacs, avec le compte de l'appli Ecovacs Home"),
    every: t("toutes les 30 s"),
    reads: t(
      "état, batterie, puissance d'aspiration, erreur, surface et durée du nettoyage"
    ),
    writes: t(
      "lancer, mettre en pause, arrêter, renvoyer à la base, localiser, puissance d'aspiration"
    ),
    note: t(
      "Aspirateurs Deebot de l'appli Ecovacs Home (T8 à T30, X1 à X8, N8 à N30, OZMO, Ultra…). Les tondeuses GOAT, les plus anciens Deebot et le nettoyage pièce par pièce viendront plus tard."
    ),
  },
  roborock: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Réseau local (TCP 58867), avec la clé que le compte Roborock donne une fois ; les robots s'annoncent sur le port UDP 58866"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "état, batterie, puissance d'aspiration, erreur, surface et durée du dernier nettoyage"
    ),
    writes: t(
      "lancer, mettre en pause, arrêter, renvoyer à la base, localiser, puissance d'aspiration"
    ),
    note: t(
      "Aspirateurs de l'appli Roborock (S5 à S8, Q5 à Q8, Qrevo, Saros). Les laveurs de sols, les Q7 et Q10, les robots de l'appli Mi Home et le nettoyage pièce par pièce viendront plus tard."
    ),
  },
  switchbot: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API officielle de SwitchBot, avec le jeton et la clé secrète du compte"
    ),
    every: t("toutes les minutes, moins souvent au-delà de 5 appareils"),
    reads: t(
      "marche et arrêt et puissance des prises, position des rideaux et stores, température, humidité et CO₂, ouverture, mouvement, fuite d'eau, lumières, serrures"
    ),
    writes: t(
      "marche et arrêt, position et arrêt des rideaux, intensité, blanc et couleur, verrouillage et déverrouillage"
    ),
    note: t(
      "SwitchBot limite à 10 000 appels par jour : chaque appareil est lu au rythme que cela permet. Les appareils doivent avoir leur service cloud activé dans l'appli ; la commande en Bluetooth direct viendra plus tard."
    ),
  },
  meross: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "HTTP local des appareils Meross, avec la clé du compte Meross ou saisie ici : le cloud ne sert qu'à donner cette clé"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt de chaque prise, puissance, tension et intensité des prises qui les mesurent, état, intensité, blanc et couleur des lumières, position des volets, porte de garage ouverte ou fermée"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc et couleur, position et arrêt des volets, ouverture et fermeture de la porte de garage"
    ),
    note: t(
      "Prises, multiprises, interrupteurs, ampoules, volets roulants et portes de garage Meross en Wi-Fi. Les thermostats et les appareils reliés au hub Meross viendront ensuite."
    ),
  },
  xiaomi: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Protocole local miIO (UDP 54321), chiffré avec le jeton du compte Xiaomi ou saisi ici ; la description de chaque modèle vient de miot-spec.org, une fois"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "marche et arrêt, puissance des prises qui la mesurent, intensité, blanc et couleur des lumières, vitesse, mode et oscillation des ventilateurs et purificateurs, position des rideaux, température, humidité, CO₂ et PM2,5"
    ),
    writes: t(
      "marche et arrêt, intensité, blanc et couleur, vitesse, mode et oscillation, position et arrêt des rideaux"
    ),
    note: t(
      "Appareils Xiaomi en Wi-Fi qui suivent la spécification MIoT (la plupart depuis 2019). Les capteurs Bluetooth passent par le module Bluetooth ; les lumières Yeelight ont aussi leur propre module."
    ),
  },
  govee: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API locale de Govee (UDP), sans compte : la lumière répond sur le port 4002 du serveur"
    ),
    every: t("toutes les 10 s"),
    reads: t("marche et arrêt, intensité, blanc ou couleur"),
    writes: t("marche et arrêt, intensité, blanc, couleur"),
    note: t(
      "Activez « Contrôle LAN » dans les réglages de la lumière (application Govee Home) et donnez son adresse IP, affichée dans les infos de l'appareil. La recherche sur le réseau ne la trouve pas encore. Breezone doit pouvoir recevoir sur le port UDP 4002."
    ),
  },
  elgato: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("API locale des lumières Elgato : sans compte"),
    every: t("toutes les 15 s"),
    reads: t(
      "marche et arrêt, intensité, blanc des Key Light, couleur du Light Strip"
    ),
    writes: t("marche et arrêt, intensité, blanc, couleur"),
    note: t(
      "Key Light, Key Light Air, Key Light Mini, Ring Light et Light Strip déjà connectés au Wi-Fi avec l'appli Control Center."
    ),
  },
  wled: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API JSON locale du contrôleur WLED : sans compte ni mot de passe"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "marche et arrêt, intensité, couleur et blanc du ruban et de chaque segment, effet, palette et préréglage en cours"
    ),
    writes: t(
      "marche et arrêt, intensité, couleur, blanc, effet, palette et préréglage"
    ),
    note: t(
      "Avec plusieurs segments, chacun devient une lumière. Les effets, palettes et préréglages se créent dans l'interface de WLED."
    ),
  },
  broadlink: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "UDP local chiffré, sans compte Broadlink : trouvé par la recherche réseau"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "marche et arrêt des prises et multiprises, puissance (SP2, SP3S, SP4), température et humidité (A1, RM pro, RM4 avec son câble)"
    ),
    writes: t(
      "marche et arrêt, codes infrarouges et radio des télécommandes RM"
    ),
    note: t(
      "Les codes s'apprennent ici, rangés par appareil (téléviseur, ventilateur…) : infrarouge sur tous les RM, radio aussi sur les RM pro et RM4 pro. Ceux appris ailleurs s'importent (fichier JSON, codes en base64). Un appareil verrouillé dans l'application Broadlink refuse Breezone : désactivez « Verrouiller l'appareil »."
    ),
  },
  anker: {
    icon: PlugZap,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Modbus TCP en local (port 502), à activer dans l'application Anker : appareil › réglages › « Three-Party Control Settings »"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "prise : état, puissance, tension, intensité et énergie ; compteur : puissance (par phase en triphasé), énergie soutirée et injectée, second jeu de pinces s'il est utilisé"
    ),
    writes: t("marche et arrêt de la prise"),
    note: t(
      "Smart Plug Gen 2 et Smart Meter Gen 2 seulement. La SolarBank n'a pas d'accès local : elle passe par le cloud d'Anker."
    ),
  },
  tydom: {
    icon: Blinds,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "WebSocket local de la passerelle Tydom (adresse MAC et mot de passe de la passerelle) : le cloud Delta Dore ne sert qu'à donner ce mot de passe, s'il n'est pas saisi"
    ),
    every: t("toutes les 30 s, et dès que la passerelle signale un changement"),
    reads: t("position des volets et stores, état et intensité des lumières"),
    writes: t(
      "ouverture, fermeture et arrêt des volets, marche, arrêt et intensité des lumières"
    ),
    note: t(
      "Le mot de passe est celui de la passerelle, pas celui du compte Delta Dore. Il n'est souvent sur aucune étiquette : laissez-le vide et connectez le compte Delta Dore, qui le donne. Les autres appareils (alarme, chauffage, capteurs…) apparaissent dans le diagnostic du module, pour être pris en charge ensuite."
    ),
  },
  tplink: {
    icon: Plug,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Protocole local des prises et ampoules TP-Link (Kasa, Tapo) : le compte TP-Link sert seulement à ouvrir la session locale, rien ne passe par le cloud"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "état des prises et des multiprises voie par voie, intensité et couleur des ampoules, puissance et énergie du jour"
    ),
    writes: t("marche et arrêt, intensité, température de blanc et couleur"),
    note: t(
      "Les Tapo et les Kasa récentes demandent l'adresse e-mail et le mot de passe du compte TP-Link (celui de l'application) : ils restent chiffrés sur le serveur."
    ),
  },
  unifiprotect: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API d'intégration de la console UniFi sur le réseau local, avec une clé d'API ; événements reçus aussitôt"
    ),
    every: t("toutes les 10 s, et dès qu'un événement arrive"),
    reads: t(
      "image de chaque caméra, en ligne ou non, mouvement et ce qui a été vu (personne, véhicule, animal, colis), coups de sonnette ; détecteur des projecteurs ; portes et fenêtres, mouvement, température, humidité, luminosité et fuites des capteurs"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Créez la clé dans UniFi OS › Paramètres › Control Plane › Intégrations (Protect 5.3 ou plus). Le direct vidéo viendra plus tard ; un coup de sonnette sert dans les automatismes comme l'appui d'un bouton."
    ),
  },
  freebox: {
    icon: Router,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale de Freebox OS, acceptée une fois sur l'écran de la box, sans compte"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "téléphones présents, connexion Internet et débits en cours, Wi-Fi ; sur une Freebox Delta, contacts de porte, détecteurs de mouvement, volets et alarme"
    ),
    writes: t("Wi-Fi ; volets et alarme d'une Freebox Delta"),
    note: t(
      "Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone. Pour couper le Wi-Fi et commander la maison, cochez « Modification des réglages de la Freebox » et « Gestion de l'alarme et maison connectée » pour Breezone dans Freebox OS › Paramètres › Gestion des accès › Applications."
    ),
  },
  livebox: {
    icon: Router,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Interface locale de la Livebox, avec le mot de passe administrateur de sa page web"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "téléphones présents, connexion Internet, Wi-Fi et Wi-Fi des invités"
    ),
    writes: t("Wi-Fi et Wi-Fi des invités"),
    note: t(
      "Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone."
    ),
  },
  unifi: {
    icon: Router,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale de UniFi Network, avec une clé d'API de la console ou un utilisateur local"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "appareils présents, connexion Internet et débits en cours (avec une passerelle UniFi), état de chaque réseau Wi-Fi"
    ),
    writes: t("chaque réseau Wi-Fi, à activer ou couper"),
    note: t(
      "Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone. L'utilisateur local doit être administrateur de Network, sans double authentification."
    ),
  },
  fritzbox: {
    icon: Router,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Interfaces locales de la FRITZ!Box, avec un utilisateur de la box"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "téléphones présents, connexion Internet et débits en cours, Wi-Fi invité ; prises FRITZ!DECT avec leur puissance et leur consommation, têtes thermostatiques, volets, ampoules, contacts de porte et de fenêtre, température et humidité"
    ),
    writes: t(
      "Wi-Fi invité, marche et arrêt des prises, consigne et arrêt des thermostats, position des volets, ampoules (intensité, blanc, couleur)"
    ),
    note: t(
      "Dans la FRITZ!Box (Système › Utilisateurs FRITZ!Box), donnez à l'utilisateur le droit « Paramètres FRITZ!Box » pour le réseau, et le droit « Smart Home » pour les appareils FRITZ!DECT : avec un seul des deux, vous n'aurez que cette partie. Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone."
    ),
  },
  miele: {
    icon: WashingMachine,
    tone: "bg-cool/15 text-cool",
    connection: t("API officielle de Miele, avec le compte de l'appli Miele"),
    every: t("toutes les minutes"),
    reads: t(
      "état et temps restant du programme, porte, énergie et eau du programme, températures des réfrigérateurs et des fours, fin de programme"
    ),
    writes: t(
      "départ, pause et arrêt des lave-linge, sèche-linge et lave-vaisselle, consigne des réfrigérateurs, lumière, aspirateurs robots"
    ),
    note: t(
      "Pour lancer un appareil, activez le démarrage à distance sur l'appareil et préparez-y le programme. Ce qui chauffe (four, table de cuisson) n'est jamais mis en marche par Breezone."
    ),
  },
  vesync: {
    icon: Fan,
    tone: "bg-cool/15 text-cool",
    connection: t("Cloud de VeSync, avec le compte de l'appli"),
    every: t("toutes les minutes"),
    reads: t(
      "marche et arrêt, vitesse, mode, particules fines, filtre, humidité, réservoir d'eau, puissance et consommation des prises"
    ),
    writes: t(
      "marche et arrêt, vitesse, mode, humidité voulue, écran, sécurité enfants"
    ),
    note: t(
      "Purificateurs, humidificateurs et ventilateur colonne Levoit, prises Etekcity. VeSync limite le nombre d'appels par jour : un changement fait dans l'appli arrive en une minute."
    ),
  },
  roomba: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Réseau local, avec le mot de passe de chaque robot que le compte iRobot donne une fois"
    ),
    every: t("en direct"),
    reads: t("état, batterie, erreur, surface et durée du nettoyage"),
    writes: t(
      "lancer, mettre en pause, arrêter, renvoyer à la base, localiser"
    ),
    note: t(
      "Un robot n'accepte qu'une connexion locale : fermez les autres applications domotiques qui l'utilisent. L'appli iRobot continue de fonctionner. Les Roomba sans Wi-Fi ne sont pas pris en charge."
    ),
  },
  dreame: {
    icon: Plug,
    tone: "bg-primary/15 text-primary",
    connection: t("Cloud de Dreame, avec le compte de l'appli Dreamehome"),
    every: t("toutes les 30 s"),
    reads: t(
      "état, batterie, puissance d'aspiration, erreur, surface et durée du nettoyage"
    ),
    writes: t(
      "lancer, mettre en pause, arrêter, renvoyer à la base, localiser, puissance d'aspiration"
    ),
    note: t(
      "Un robot relié à l'appli Mi Home n'est pas dans le compte Dreame : reliez-le d'abord à l'appli Dreamehome. Le lavage du sol et le nettoyage pièce par pièce se règlent dans l'appli."
    ),
  },
  solaredge: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Modbus TCP sur le réseau local (port 1502 ou 502) : sans compte"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "production et énergie de l'onduleur, puissance et énergies du compteur, charge et puissance de la batterie"
    ),
    writes: t("réserve de la batterie"),
    note: t(
      "Modbus TCP est désactivé d'origine. Votre installateur l'active avec SetApp (Communication › Modbus TCP) ; sur un onduleur à écran, dans son menu Communication › LAN. L'onduleur n'accepte qu'une connexion à la fois : si un autre logiciel le lit déjà en Modbus TCP, arrêtez-le."
    ),
  },
  huawei_solar: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Modbus TCP sur le réseau local, par le module SDongle ou le Wi-Fi de l'onduleur : sans compte"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "production et énergie de l'onduleur, chaque entrée de panneaux, puissance et énergies du compteur, charge et puissance de la batterie"
    ),
    writes: t(
      "mode de la batterie : autoconsommation, heures creuses, tout au réseau"
    ),
    note: t(
      "Activez Modbus TCP « sans restriction » avec l'application FusionSolar, connectée au Wi-Fi de l'onduleur avec le compte installateur (Paramètres › Paramètres de communication › Modbus TCP). L'onduleur n'accepte qu'une connexion à la fois : si un autre logiciel le lit déjà en Modbus TCP, arrêtez-le."
    ),
  },
  solarman: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Protocole local du boîtier Solarman (port 8899) : sans compte"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "production et énergie de l'onduleur, chaque entrée de panneaux, réseau, charge et puissance de la batterie"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "L'onduleur et son boîtier sont trouvés et reconnus tout seuls. S'il ne l'est pas, choisissez-le dans la liste. Sans batterie, le boîtier s'éteint la nuit avec l'onduleur. Pour un micro-onduleur Deye, prenez le module Deye."
    ),
  },
  apsystems: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "API locale de l'EZ1, ou protocole local de la passerelle ECU : sans compte"
    ),
    every: t("toutes les 30 s"),
    reads: t("production et énergie de l'onduleur, chaque panneau"),
    writes: t("marche et puissance maximale d'un EZ1"),
    note: t(
      "EZ1 : activez le « mode local » en continu dans l'application AP EasyPower. ECU : aucune préparation. L'onduleur s'éteint la nuit. Une passerelle ECU se lit toutes les 5 minutes : elle ne se met pas à jour plus souvent."
    ),
  },
  marstek: {
    icon: BatteryMedium,
    tone: "bg-success/15 text-success",
    connection: t("API locale de la batterie (UDP, port 30000) : sans compte"),
    every: t("toutes les 60 s"),
    reads: t("charge et puissance de la batterie, compteur du réseau"),
    writes: t(
      "mode de la batterie, puissance de charge ou de décharge imposée"
    ),
    note: t(
      "Activez d'abord l'API locale (« Open API ») dans l'application Marstek, port 30000. Le mode « Puissance imposée » dure tant que Breezone tourne : s'il s'arrête, la batterie revient à l'arrêt au bout de quelques minutes. Le mode manuel à horaires se règle dans l'application Marstek."
    ),
  },
  zendure: {
    icon: BatteryMedium,
    tone: "bg-success/15 text-success",
    connection: t("API locale de la batterie : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "charge et puissance de la batterie, panneaux, sortie vers la maison"
    ),
    writes: t(
      "sens (charge ou décharge), puissances, charge minimale et maximale"
    ),
    note: t(
      "Si la batterie ne répond pas : dans l'application Zendure, ajoutez-lui un gestionnaire d'énergie (HEMS), puis quittez-le ; son accès local s'active. Les anciens Hub, Hyper et Ace n'ont pas d'accès local."
    ),
  },
  linky_tic: {
    icon: Gauge,
    tone: "bg-success/15 text-success",
    connection: t(
      "Sortie client (TIC) du compteur, par un lecteur du réseau local : sans compte"
    ),
    every: t("en direct, à chaque trame du compteur"),
    reads: t(
      "puissance, énergie par tarif, tarif en cours, couleurs Tempo du jour et du lendemain"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Il faut un lecteur branché sur les bornes I1 et I2 du compteur, qui envoie ses trames en TCP. Le mode du compteur, historique ou standard, est reconnu tout seul. Le mode standard, plus complet (tension, injection solaire), se demande gratuitement à votre fournisseur."
    ),
  },
  sma: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Page web de l'onduleur avec son mot de passe, ou Modbus TCP, sur le réseau local"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "production et énergie de l'onduleur, puissance et énergies du réseau, charge et puissance de la batterie"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Avec le mot de passe « Utilisateur » de la page web de l'onduleur, il n'y a rien à activer. Sans lui, l'installateur doit activer Modbus TCP. Le Sunny Home Manager et l'Energy Meter sont lus à travers l'onduleur."
    ),
  },
  modbus_registers: {
    icon: Cpu,
    tone: "bg-cool/15 text-cool",
    connection: t("Modbus TCP sur le réseau local"),
    every: t("toutes les 30 s"),
    reads: t(
      "les registres de votre liste ; puissance et énergies d'un compteur Eastron"
    ),
    writes: t("les registres marqués « écriture »"),
    note: t(
      "Pour qui connaît la table Modbus de son appareil. Seuls les registres marqués « écriture » peuvent changer. Un appareil RS-485 passe par une passerelle vers Modbus TCP."
    ),
  },
  bbox: {
    icon: Router,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale de la Bbox, avec le mot de passe administrateur de sa page web"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "téléphones présents, connexion Internet, Wi-Fi et Wi-Fi des invités"
    ),
    writes: t("Wi-Fi et Wi-Fi des invités"),
    note: t(
      "Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone."
    ),
  },
  sfr_box: {
    icon: Router,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale de la SFR Box, avec le mot de passe administrateur de sa page web"
    ),
    every: t("toutes les 30 s"),
    reads: t("téléphones présents, connexion Internet et débits de la ligne"),
    writes: t("rien : lecture seule"),
    note: t(
      "Une présence par téléphone suivi. Sans choix de votre part, ce sont les téléphones connectés au moment de l'ajout ; vous pouvez indiquer d'autres appareils par leur nom dans la box. Un téléphone en veille quitte le Wi-Fi par moments : il n'est absent qu'après 5 minutes, à régler. Gardez une adresse Wi-Fi fixe (pas « privée tournante ») pour ce réseau sur le téléphone."
    ),
  },
  renault: {
    icon: Car,
    tone: "bg-cool/15 text-cool",
    connection: t("Compte My Renault, MyDacia ou Alpine (cloud)"),
    every: t("toutes les 10 min, plus souvent après une commande"),
    reads: t(
      "batterie, autonomie, branchement, puissance de charge, kilométrage, portes"
    ),
    writes: t(
      "lancer la charge et la climatisation ; limite de charge des modèles récents"
    ),
    note: t(
      "Europe seulement. La plupart des modèles acceptent de lancer la charge, pas de l'arrêter : Breezone n'affiche que ce que la voiture accepte. Une voiture donne ses valeurs quand elle veut : elles peuvent dater de quelques minutes."
    ),
  },
  hyundai_kia: {
    icon: Car,
    tone: "bg-cool/15 text-cool",
    connection: t("Compte Bluelink ou Kia Connect (cloud)"),
    every: t("toutes les 15 min, plus souvent après une commande"),
    reads: t(
      "batterie, autonomie, charge, climatisation, portes et vitres, kilométrage"
    ),
    writes: t("verrouillage, charge et sa limite, climatisation"),
    note: t(
      "Europe seulement. Breezone lit le dernier état envoyé par la voiture et ne la réveille pas, pour ménager sa batterie. Les commandes demandent souvent le code PIN de l'application."
    ),
  },
  viessmann: {
    icon: Flame,
    tone: "bg-warning/15 text-warning",
    connection: t("API officielle de Viessmann, avec le compte ViCare"),
    every: t("toutes les 2 min"),
    reads: t(
      "circuits de chauffage, eau chaude, températures, compresseur et brûleur, énergies, batterie et panneaux"
    ),
    writes: t("mode et consigne de chaque circuit, eau chaude, ventilation"),
    note: t(
      "Viessmann accepte 1 450 lectures par jour : Breezone lit toutes les 2 minutes, plus rarement avec plusieurs passerelles. Certaines mesures ne sont données qu'avec une offre payante de Viessmann."
    ),
  },
  ondilo: {
    icon: Waves,
    tone: "bg-cool/15 text-cool",
    connection: t("API officielle d'Ondilo, avec le compte de l'appli ICO"),
    every: t("toutes les 20 min"),
    reads: t("température, pH, redox, sel, batterie, conseil en cours"),
    writes: t("rien : lecture seule"),
    note: t(
      "L'analyseur mesure une fois par heure environ. Breezone ne règle rien : il montre les mesures et les conseils."
    ),
  },
  gardena: {
    icon: Sprout,
    tone: "bg-success/15 text-success",
    connection: t("API officielle de Gardena, avec le compte de l'appli"),
    every: t("en direct"),
    reads: t(
      "vannes, tondeuse, prises, humidité et température du sol, batteries"
    ),
    writes: t("arrosage et sa durée, tondeuse, prises"),
    note: t(
      "Gardena accepte 700 appels par semaine : les changements arrivent en direct, sans être redemandés. L'arrosage lancé d'ici dure ce que vous avez réglé, 30 minutes au départ, puis s'arrête seul."
    ),
  },
  ecoflow: {
    icon: BatteryMedium,
    tone: "bg-success/15 text-success",
    connection: t("API officielle d'EcoFlow, avec une clé gratuite"),
    every: t("toutes les 30 s"),
    reads: t(
      "charge et puissance de la batterie, panneaux, réseau, consommation"
    ),
    writes: t(
      "sorties, limites de charge et de décharge, puissance envoyée à la maison"
    ),
    note: t(
      "EcoFlow n'ouvre pas ses appareils sur le réseau local. Seuls les appareils allumés et connectés apparaissent. Chaque famille donne ce qu'elle sait : certaines ne se lisent qu'en partie."
    ),
  },
  tesla: {
    icon: Car,
    tone: "bg-destructive/15 text-destructive",
    connection: t("Compte Teslemetry ou Tessie (cloud, payant)"),
    every: t("voiture : 15 min, 5 min en charge ; maison : 2 min"),
    reads: t(
      "batterie, autonomie, charge, températures, portes ; Powerwall, panneaux, réseau"
    ),
    writes: t(
      "charge et sa limite, climatisation, verrouillage, klaxon, phares ; mode et réserve du Powerwall"
    ),
    note: t(
      "Breezone ne réveille jamais la voiture pour la lire : endormie, elle garde son dernier état. Une commande, elle, la réveille. Teslemetry et Tessie sont payants et comptent les lectures. Un Powerwall 2 se lit sans abonnement avec le module Tesla Powerwall."
    ),
  },
  powerwall: {
    icon: BatteryMedium,
    tone: "bg-success/15 text-success",
    connection: t("Page web locale du Gateway, avec son mot de passe"),
    every: t("toutes les 15 s"),
    reads: t(
      "charge et puissance de la batterie, réseau, panneaux, maison, présence du réseau électrique"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Powerwall 2 et Powerwall+ seulement : le Powerwall 3 n'a pas d'accès local, il passe par le module Tesla. Donnez une adresse fixe au Gateway dans la box."
    ),
  },
  ikea: {
    icon: House,
    tone: "bg-cool/15 text-cool",
    connection: t("Réseau local, avec le bouton du hub"),
    every: t("en direct"),
    reads: t(
      "lumières, prises et leur consommation, stores, purificateurs, capteurs, télécommandes"
    ),
    writes: t("lumières, prises, stores, purificateurs, scènes du hub"),
    note: t(
      "L'ancienne passerelle TRÅDFRI (blanche, ronde) n'est pas prise en charge : ses appareils s'associent à une DIRIGERA, ou directement en Zigbee."
    ),
  },
  dahua: {
    icon: Cctv,
    tone: "bg-cool/15 text-cool",
    connection: t("Réseau local"),
    every: t("en direct"),
    reads: t("image, vidéo en direct, mouvement, personne, véhicule, sonnette"),
    writes: t(
      "détection de mouvement, projecteur et sirène selon le modèle, ouverture de la porte d'un visiophone"
    ),
    note: t(
      "Une caméra Dahua bloque le compte un moment après plusieurs mots de passe refusés. Une Imou doit avoir l'accès local activé dans son application ; les modèles sur batterie n'en ont pas."
    ),
  },
  klf200: {
    icon: Blinds,
    tone: "bg-cool/15 text-cool",
    connection: t("Réseau local"),
    every: t("en direct"),
    reads: t("position des fenêtres, volets et stores, lames, pluie"),
    writes: t(
      "ouverture, fermeture, position, lames, lumières et prises io, programmes de la passerelle"
    ),
    note: t(
      "La passerelle doit être reliée à la box par un câble réseau et ne garde que deux connexions. Il lui arrive de ne plus répondre : la débrancher un instant suffit. L'autre passerelle VELUX (KIX 300) s'ajoute avec le module HomeKit."
    ),
  },
  rfxcom: {
    icon: Radio,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, par une passerelle série"),
    every: t("en direct"),
    reads: t(
      "sondes de température, d'humidité, de pluie et de vent, compteurs, détecteurs, télécommandes"
    ),
    writes: t("volets Somfy RTS, prises et lumières Chacon DiO"),
    note: t(
      "Le RFXtrx est une clé USB : il faut un appareil qui mette son port série sur le réseau, comme un Raspberry Pi avec ser2net. Une sonde apparaît dès son deuxième message. Un volet Somfy RTS ne dit pas sa position : Breezone montre la dernière commande."
    ),
  },
  knx: {
    icon: Network,
    tone: "bg-success/15 text-success",
    connection: t("Réseau local"),
    every: t("en direct"),
    reads: t(
      "lumières, prises, volets, thermostats, sondes, détecteurs, boutons muraux"
    ),
    writes: t("lumières, prises, volets, consignes, scènes"),
    note: t(
      "Breezone lit la valeur de chaque adresse au démarrage, puis suit le bus. L'interface prête l'une de ses connexions : fermez ETS si elle n'en a qu'une. KNX IP Secure n'est pas pris en charge."
    ),
  },
  ocpp: {
    icon: PlugZap,
    tone: "bg-success/15 text-success",
    connection: t("Réseau local : la borne se connecte à Breezone"),
    every: t("en direct"),
    reads: t("état, puissance, intensité, énergie de la charge et du compteur"),
    writes: t("lancer et arrêter la charge, intensité, énergie à ajouter"),
    note: t(
      "Ajoutez le module, puis donnez à la borne, dans son application, l'adresse du serveur OCPP affichée par Breezone. Une borne n'a qu'un seul serveur OCPP : elle quitte celui d'avant. OCPP 1.6 seulement."
    ),
  },
  cozytouch: {
    icon: Flame,
    tone: "bg-warning/15 text-warning",
    connection: t("Compte Cozytouch (cloud)"),
    every: t("toutes les minutes"),
    reads: t("températures, modes, eau chaude, consommation"),
    writes: t(
      "marche, mode et consigne des radiateurs, pompes à chaleur, climatiseurs et chauffe-eau"
    ),
    note: t(
      "Les absences, les programmes de la semaine et l'oscillation des climatiseurs se règlent dans l'application Cozytouch."
    ),
  },
  vaillant: {
    icon: Flame,
    tone: "bg-success/15 text-success",
    connection: t("Compte myVAILLANT, MiGo Link (cloud)"),
    every: t("toutes les minutes"),
    reads: t(
      "zones, thermostats, têtes de radiateurs, eau chaude, pression, défauts"
    ),
    writes: t("mode et consigne de chaque zone, eau chaude"),
    note: t(
      "Une consigne changée depuis Breezone tient trois heures, puis le programme reprend. Le refroidissement, les vacances et la ventilation ne sont pas pris en charge."
    ),
  },
  growatt: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Compte ShinePhone (cloud)"),
    every: t("toutes les 5 min"),
    reads: t("production, batterie, réseau, énergie du jour"),
    writes: t("rien : lecture seule"),
    note: t(
      "Growatt met ses valeurs à jour toutes les 5 minutes environ et bloque un compte qui les demande trop souvent."
    ),
  },
  easee: {
    icon: PlugZap,
    tone: "bg-success/15 text-success",
    connection: t("Compte Easee (cloud)"),
    every: t("toutes les minutes"),
    reads: t("état, intensité, puissance, énergie de la charge et du compteur"),
    writes: t("lancer et arrêter la charge, intensité, verrouillage"),
    note: t(
      "Une borne Easee n'a pas d'accès local. Pour piloter sa charge sans le cloud, il faut une borne OCPP."
    ),
  },
  wallbox: {
    icon: PlugZap,
    tone: "bg-cool/15 text-cool",
    connection: t("Compte myWallbox (cloud)"),
    every: t("toutes les minutes"),
    reads: t(
      "état, intensité, puissance, énergie de la charge, batterie de la voiture sur Quasar"
    ),
    writes: t(
      "lancer et arrêter la charge, intensité, verrouillage, charge solaire"
    ),
    note: t(
      "Le compte doit être administrateur de la borne pour la commander. La plupart des bornes Wallbox acceptent aussi OCPP, sans cloud."
    ),
  },
  stellantis: {
    icon: Car,
    tone: "bg-cool/15 text-cool",
    connection: t("Compte MyPeugeot, MyCitroën, MyDS ou MyOpel (cloud)"),
    every: t("toutes les minutes"),
    reads: t(
      "batterie, autonomie, charge, carburant, kilométrage, portes, verrouillage"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Lecture seule. La première connexion se fait sur un ordinateur, en copiant une adresse du navigateur. Les Fiat, Jeep et Alfa Romeo ont un autre service, non pris en charge."
    ),
  },
  hon: {
    icon: WashingMachine,
    tone: "bg-cool/15 text-cool",
    connection: t("Compte hOn (cloud)"),
    every: t("toutes les minutes"),
    reads: t("état, temps restant, températures, portes, énergie et eau"),
    writes: t(
      "climatiseurs, réfrigérateurs, hottes ; lancer, suspendre et arrêter un lave-linge"
    ),
    note: t(
      "Par sécurité, Breezone ne lance ni four, ni plaque, ni sèche-linge. Pour lancer un lave-linge, activez d'abord la commande à distance sur l'appareil."
    ),
  },
  enocean: {
    icon: Radio,
    tone: "bg-success/15 text-success",
    connection: t("Réseau local, par une passerelle série"),
    every: t("en direct"),
    reads: t("interrupteurs, contacts, détecteurs, sondes, compteurs"),
    writes: t("lumières, prises, volets, fil pilote"),
    note: t(
      "La clé EnOcean se branche en USB : il faut un appareil qui mette son port série sur le réseau, comme un Raspberry Pi avec ser2net. Les têtes de radiateur et les messages chiffrés ne sont pas pris en charge."
    ),
  },
  eufy: {
    icon: Cctv,
    tone: "bg-cool/15 text-cool",
    connection: t("Compte eufy (cloud) ; mode de la base par le réseau local"),
    every: t("en direct"),
    reads: t(
      "mouvement, sonnerie, dernière image, ouvertures, batteries, serrures"
    ),
    writes: t("mode de la base : absent, maison, désarmé, programmation"),
    note: t(
      "eufy n'admet qu'une connexion par compte : créez-en un pour Breezone et invitez-le dans votre maison comme administrateur. Pas de vidéo en direct, ni de commande des serrures. Les images des bases HomeBase 3 sont chiffrées pour l'application seule."
    ),
  },
  frisquet: {
    icon: Flame,
    tone: "bg-destructive/15 text-destructive",
    connection: t("Compte Frisquet Connect (cloud)"),
    every: t("toutes les minutes"),
    reads: t("zones, températures, eau chaude, consommation de gaz, alarmes"),
    writes: t(
      "mode et consigne de chaque zone, eau chaude, dérogation et boost"
    ),
    note: t(
      "Il faut le boîtier Frisquet Connect, relié à la chaudière. Un changement met une minute ou deux à l'atteindre."
    ),
  },
  withings: {
    icon: Gauge,
    tone: "bg-success/15 text-success",
    connection: t("API officielle de Withings, avec une application gratuite"),
    every: t("toutes les 5 min"),
    reads: t("poids, masse grasse, tension, température, pas, sommeil"),
    writes: t("rien : lecture seule"),
    note: t(
      "Ce sont des données de santé : elles restent sur votre Breezone, et toute personne qui voit ses appareils peut les lire."
    ),
  },
  grdf: {
    icon: Flame,
    tone: "bg-cool/15 text-cool",
    connection: t("Espace client GRDF"),
    every: t("toutes les 15 min"),
    reads: t("consommation de gaz de chaque jour, du mois et de l'année"),
    writes: t("rien : lecture seule"),
    note: t("GRDF publie ses relevés avec un à trois jours de retard."),
  },
  enki: {
    icon: House,
    tone: "bg-success/15 text-success",
    connection: t("Compte Enki (cloud)"),
    every: t("toutes les minutes"),
    reads: t(
      "lampes, prises et leur puissance, volets, radiateurs, détecteurs"
    ),
    writes: t(
      "lampes, ventilateurs, prises, volets, radiateurs, climatiseurs, scénarios"
    ),
    note: t(
      "Un compte ouvert avec Google ou Apple n'a pas de mot de passe : ajoutez-en un dans l'application Enki. Les caméras, sirènes, portails et chauffe-eau ne sont pas pris en charge."
    ),
  },
  zehnder: {
    icon: Fan,
    tone: "bg-destructive/15 text-destructive",
    connection: t("Réseau local"),
    every: t("en direct"),
    reads: t(
      "vitesse, débits, températures et humidité de l'air, bypass, filtres, consommation"
    ),
    writes: t(
      "vitesse, mode automatique, boost, bypass, profil de température"
    ),
    note: t(
      "La passerelle ComfoConnect n'accepte qu'une application à la fois : fermez celle de Zehnder. Le module ComfoClime n'est pas pris en charge."
    ),
  },
  automower: {
    icon: Sprout,
    tone: "bg-cool/15 text-cool",
    connection: t("API officielle de Husqvarna, avec une application gratuite"),
    every: t("en direct"),
    reads: t("activité, batterie, prochain départ, problème, heures de coupe"),
    writes: t("tonte, pause, retour à la station, hauteur de coupe"),
    note: t(
      "Husqvarna limite le nombre d'appels : les changements arrivent en direct, sans être redemandés."
    ),
  },
  ariston: {
    icon: Flame,
    tone: "bg-destructive/15 text-destructive",
    connection: t("Compte Ariston NET (cloud)"),
    every: t("toutes les 3 min"),
    reads: t("zones, températures, eau chaude, état"),
    writes: t("mode et consigne de chaque zone, eau chaude, chauffe-eau"),
    note: t(
      "Ariston limite le nombre de lectures : fermez l'application si Breezone n'obtient plus de réponse."
    ),
  },
  electrolux: {
    icon: WashingMachine,
    tone: "bg-success/15 text-success",
    connection: t("API officielle d'Electrolux, avec une clé gratuite"),
    every: t("toutes les minutes"),
    reads: t("état, temps restant, portes, températures, qualité de l'air"),
    writes: t(
      "climatiseurs, purificateurs, aspirateurs, réfrigérateurs ; suspendre et arrêter un programme"
    ),
    note: t(
      "Par sécurité, Breezone ne lance rien qui chauffe. Electrolux accepte 5 000 appels par jour : avec beaucoup d'appareils, les lectures s'espacent."
    ),
  },
  atmo_france: {
    icon: Sprout,
    tone: "bg-success/15 text-success",
    connection: t("Atmo Data, avec un compte gratuit"),
    every: t("quelques fois par jour"),
    reads: t(
      "indice de l'air, pollens et épisodes de pollution, aujourd'hui et demain"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Des prévisions par commune, publiées une fois par jour : ce n'est pas une mesure chez vous."
    ),
  },
  bosch_shc: {
    icon: House,
    tone: "bg-cool/15 text-cool",
    connection: t("Réseau local"),
    every: t("en direct"),
    reads: t(
      "températures, ouvertures, mouvement, fumée, fuites, consommation, alarme"
    ),
    writes: t(
      "chauffage par pièce, volets, prises, lumières, alarme, scénarios"
    ),
    note: t(
      "L'image des caméras Eyes et 360° ne sort pas de l'application Bosch : seuls leur éclairage et leur mode privé se commandent d'ici."
    ),
  },
  victron: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Modbus TCP sur le réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production, panneaux, réseau, charge et puissance de la batterie"),
    writes: t("mode et charge minimale de la batterie"),
    note: t("Activez Modbus TCP sur le boîtier GX : Paramètres › Intégrations (ou Services) › Modbus TCP. Un régulateur seul, sans boîtier GX, n'est pas pris en charge."),
  },
  sungrow: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Modbus TCP sur le réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production, panneaux, réseau, charge et puissance de la batterie"),
    writes: t("charge minimale de la batterie"),
    note: t("La prise LAN de l'onduleur répond mieux que le module WiNet-S en Wi-Fi. L'onduleur accepte peu de connexions à la fois : si un autre logiciel le lit déjà, arrêtez-le."),
  },
  sigenergy: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Modbus TCP sur le réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production, panneaux, réseau, charge et puissance de la batterie"),
    writes: t("rien : lecture seule"),
    note: t("Le serveur Modbus TCP est désactivé d'origine : votre installateur l'active dans l'application mySigen."),
  },
  kostal: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Modbus TCP sur le réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production, panneaux, réseau, charge et puissance de la batterie"),
    writes: t("rien : lecture seule"),
    note: t("Activez Modbus dans la page web de l'onduleur : Paramètres › Modbus/SunSpec (TCP). Le réseau n'est lu qu'avec un compteur Kostal ; ses énergies ne sont pas données."),
  },
  e3dc: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Modbus TCP sur le réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production, panneaux, réseau, charge et puissance de la batterie"),
    writes: t("rien : lecture seule"),
    note: t("Sur l'écran de la centrale, activez Modbus (Smart Functions › Smart Home) et choisissez le protocole E3/DC, pas SunSpec."),
  },
  solax: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 20 s"),
    reads: t("production, panneaux, réseau, charge et puissance de la batterie"),
    writes: t("rien : lecture seule"),
    note: t("Donnez le numéro de série du module Wi-Fi ou LAN, inscrit sur son étiquette (« Registration No »). Certains modules ne répondent qu'une fois sur leur propre Wi-Fi."),
  },
  opendtu: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production de chaque micro-onduleur et de chaque panneau, limite de puissance"),
    writes: t("limite de puissance de chaque micro-onduleur"),
    note: t("La limite de puissance demande le mot de passe d'administration d'OpenDTU. AhoyDTU n'est pas pris en charge."),
  },
  foxess: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("API officielle de FoxCloud (cloud), avec une clé gratuite"),
    every: t("toutes les 3 min"),
    reads: t("production, panneaux, réseau, charge et puissance de la batterie"),
    writes: t("charge minimale de la batterie"),
    note: t("Créez la clé sur foxesscloud.com : profil › API Management › Generate API key. FoxESS limite le nombre d'appels par jour."),
  },
  sonnen: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production, réseau, charge et puissance de la batterie, mode"),
    writes: t("mode de la batterie, charge gardée pour une coupure"),
    note: t("Le jeton se trouve dans la page web de la batterie : Software-Integration › JSON API. Pour régler la batterie, autorisez aussi l'écriture."),
  },
  openems: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production, réseau, charge et puissance de la batterie"),
    writes: t("rien : lecture seule"),
    note: t("L'application « REST/JSON Api » du gestionnaire d'énergie doit être activée. Elle est gratuite en lecture seule."),
  },
  solarlog: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 30 s"),
    reads: t("production, chaque onduleur, réseau, consommation, batterie"),
    writes: t("rien : lecture seule"),
    note: t("Dans la configuration du Solar-Log, autorisez l'interface JSON ouverte (Données › Interface JSON ouverte)."),
  },
  alphaess: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("API officielle d'AlphaESS (cloud), avec un compte gratuit"),
    every: t("toutes les minutes"),
    reads: t("production, réseau, charge et puissance de la batterie"),
    writes: t("rien : lecture seule"),
    note: t("Ouvrez un compte de développeur sur open.alphaess.com et ajoutez-y le numéro de série de votre installation : il donne l'AppID et l'AppSecret."),
  },
  beem: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Compte Beem (cloud)"),
    every: t("toutes les 2 min"),
    reads: t("production, réseau, charge et puissance de la batterie"),
    writes: t("mode et charge minimale de la batterie"),
    note: t("L'e-mail et le mot de passe sont ceux de l'application Beem. La charge minimale ne sert que dans le mode avancé."),
  },
  sunology: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production, réseau, charge et puissance des batteries, prises"),
    writes: t("prises, et leur mode : automatique, marche ou arrêt forcé"),
    note: t("Il faut le boîtier STREAM Connect. Un Linky lu par Sunology donne une puissance apparente, en VA."),
  },
  msunpv: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production, réseau, ouverture du ballon et du radiateur, températures"),
    writes: t("marche forcée, automatique ou arrêt du ballon et du radiateur"),
    note: t("Le routeur garde le mode choisi jusqu'au prochain changement."),
  },
  f1atb: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("réseau, surplus routé, ouverture de chaque action, températures"),
    writes: t("marche ou arrêt forcé de chaque action"),
    note: t("Une marche ou un arrêt forcé dure 12 heures, puis le routeur redevient automatique."),
  },
  blebox: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("état, intensité, couleur, position"),
    writes: t("lampes, rubans et leurs effets, relais, volets"),
    note: t("Les sondes et les portails BleBox ne sont pas pris en charge."),
  },
  mystrom: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 10 s"),
    reads: t("état, puissance, énergie, couleur, mouvement, luminosité, température"),
    writes: t("prises, ampoules, rubans"),
    note: t("Les boutons myStrom ne sont pas pris en charge."),
  },
  lunatone: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 10 s"),
    reads: t("état, intensité et couleur de chaque lampe"),
    writes: t("chaque lampe et chaque zone DALI, avec un fondu"),
    note: t("Les lampes doivent d'abord être adressées dans la page web de la passerelle."),
  },
  hyperion: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 10 s"),
    reads: t("marche, intensité, couleur, effet"),
    writes: t("marche, intensité, couleur, effet"),
    note: t("Seule la première instance est pilotée. Si Hyperion demande une authentification, créez un jeton dans Services réseau."),
  },
  tradfri: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 15 s"),
    reads: t("lampes, prises, stores, batteries"),
    writes: t("lampes, prises, stores et pièces"),
    note: t("Pour l'ancienne passerelle ronde ; la DIRIGERA a son propre module. Le code de sécurité est sous la passerelle. Les télécommandes et le purificateur ne sont pas pris en charge."),
  },
  niko: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 30 s"),
    reads: t("lampes, volets, températures"),
    writes: t("lampes, variateurs, volets, scènes"),
    note: t("Première génération seulement : Niko Home Control II n'est pas pris en charge. Un volet s'ouvre ou se ferme en entier. Les thermostats donnent leur température, sans réglage."),
  },
  openrgb: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("toutes les 30 s"),
    reads: t("couleur, intensité et effet de chaque élément"),
    writes: t("couleur, intensité et effet de chaque élément"),
    note: t("Dans OpenRGB, ouvrez l'onglet SDK Server et cliquez sur Start Server. Les lumières disparaissent quand l'ordinateur est éteint."),
  },
  artnet: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("aucune lecture"),
    reads: t("rien : une lampe DMX ne donne pas son état"),
    writes: t("marche, intensité, blanc et couleur"),
    note: t("Déclarez vos lampes, une par ligne : nom ; premier canal ; type. Breezone affiche le dernier état demandé."),
  },
  milight: {
    icon: Lightbulb,
    tone: "bg-warning/15 text-warning",
    connection: t("Réseau local, sans compte"),
    every: t("aucune lecture"),
    reads: t("rien : une lampe Mi-Light ne donne pas son état"),
    writes: t("marche, intensité, blanc et couleur de chaque zone"),
    note: t("Associez d'abord les ampoules à leur zone avec l'application Mi-Light. Breezone affiche le dernier état demandé : un changement fait avec la télécommande n'est pas vu."),
  },
  music_assistant: {
    icon: Music,
    tone: "bg-primary/15 text-primary",
    connection: t("Réseau local, avec un jeton de Music Assistant"),
    every: t("en direct"),
    reads: t("enceintes, titre en cours, file d'attente, groupes, favoris, bibliothèque"),
    writes: t("lecture, volume, file d'attente, groupes ; toute la musique de Music Assistant sur ses enceintes"),
    note: t("Music Assistant s'installe à part : Breezone s'y connecte, il ne l'installe pas. Le jeton se crée dans Music Assistant, dans votre profil. Une enceinte déjà ajoutée à Breezone par son propre module (Sonos…) apparaît alors deux fois : gardez celle que vous préférez."),
  },
  frigate: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API de Frigate sur le réseau local, avec un utilisateur (port 8971) ou sans (port 5000) ; ce qu'il voit arrive aussitôt, sans broker MQTT"
    ),
    every: t("en direct ; l'état des caméras toutes les 30 s"),
    reads: t(
      "chaque caméra : image, direct vidéo, mouvement et dernier objet reconnu ; une présence par objet suivi (personne, voiture, chien, colis…), sur la caméra et dans chacune de ses zones"
    ),
    writes: t(
      "détection et enregistrement de chaque caméra, avec un utilisateur administrateur"
    ),
    note: t(
      "Le direct vidéo demande que la caméra soit dans go2rtc, dans la configuration de Frigate, et que son port 8554 soit ouvert. Une voiture garée compte comme présente. Après une caméra, un objet ou une zone ajoutés dans Frigate, touchez « Tester »."
    ),
  },
  reolink: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de la caméra ou du NVR Reolink, avec son identifiant : aucun compte Reolink nécessaire"
    ),
    every: t("toutes les 5 s"),
    reads: t(
      "chaque caméra : mouvement et ce qui l'a causé (personne, véhicule, animal), coups de sonnette, image, direct vidéo, état du projecteur"
    ),
    writes: t(
      "allumer et régler le projecteur, déclencher la sirène (arrêtée seule après 3 minutes)"
    ),
    note: t(
      "Un coup de sonnette Reolink est un appui de bouton : il peut déclencher un automatisme. Pour le direct, activez RTSP dans l'application Reolink (Réglages › Réseau › Avancé › Ports) ; les caméras sur batterie n'en ont pas. Un flux principal en H.265 est remplacé par le sous-flux, lisible partout."
    ),
  },
  hikvision: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de la caméra ou de l'enregistreur Hikvision (ISAPI), avec un utilisateur de la caméra : aucun compte Hik-Connect nécessaire ; événements reçus aussitôt"
    ),
    every: t("toutes les 10 s, et dès qu'un événement arrive"),
    reads: t(
      "chaque caméra : image, direct vidéo, mouvement et ce qui l'a causé (personne, véhicule, franchissement de ligne, intrusion)"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Un utilisateur en lecture seule suffit, avec le droit de voir les événements. Les détections se règlent dans l'interface de la caméra. Après un mot de passe refusé, Breezone attend une demi-heure avant de réessayer, pour ne pas bloquer le compte."
    ),
  },
  onvif: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Protocole ONVIF de la caméra, avec un utilisateur de la caméra : aucun compte du fabricant nécessaire ; événements reçus aussitôt"
    ),
    every: t("toutes les 10 s, et dès qu'un événement arrive"),
    reads: t(
      "chaque caméra : image, direct vidéo, mouvement et ce qui l'a causé selon le modèle (personne, véhicule, animal, franchissement de ligne, intrusion), coups de sonnette, positions enregistrées"
    ),
    writes: t("aller à une position enregistrée dans la caméra"),
    note: t(
      "Activez ONVIF dans l'application de la caméra ; plusieurs marques demandent d'y créer un compte à part (Tapo : Paramètres avancés › Compte de la caméra). Une caméra Hikvision ou Reolink a son propre module, plus complet. Après un mot de passe refusé, Breezone attend une demi-heure avant de réessayer, pour ne pas bloquer le compte."
    ),
  },
  soundtouch: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale de l'enceinte (port 8090), sans compte et sans le cloud de Bose"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "lecture ou pause, volume, son coupé, titre, artiste, album ou station, pochette, position, présélections et entrées"
    ),
    writes: t(
      "lecture et pause, volume, son coupé, morceau suivant et précédent, aléatoire et répétition, jouer une présélection ou une entrée, jouer un fichier"
    ),
    note: t(
      "Les six présélections et les entrées (AUX, Bluetooth) sont les favoris de l'enceinte. Une présélection qui dépendait du cloud de Bose peut ne plus jouer depuis son arrêt. Les groupes d'enceintes SoundTouch ne sont pas repris."
    ),
  },
  nuki: {
    icon: KeyRound,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale du Nuki Bridge (port 8080), associée par son bouton, sans compte"
    ),
    every: t("toutes les 15 s"),
    reads: t(
      "état de chaque serrure et de chaque Opener, batterie, porte ouverte ou fermée, coups de sonnette"
    ),
    writes: t(
      "verrouiller, déverrouiller, ouvrir la porte ; sur un Opener, l'ouverture à la sonnerie"
    ),
    note: t(
      "Il faut un Nuki Bridge : une serrure connectée seulement en Wi-Fi ou en Thread n'a pas cette API (elle s'ajoute par Matter). Activez l'API HTTP dans l'application Nuki, gestion du bridge, puis appuyez sur le bouton du bridge pendant l'ajout. Un coup de sonnette de l'Opener est un appui de bouton : il peut déclencher un automatisme."
    ),
  },
  rainbird: {
    icon: Sprout,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Module LNK WiFi du programmateur, avec son mot de passe, sans compte"
    ),
    every: t("toutes les minutes"),
    reads: t("zones en cours d'arrosage, capteur de pluie, pause pluie"),
    writes: t(
      "arroser une zone, arrêter l'arrosage, régler la pause pluie (0 à 14 jours)"
    ),
    note: t(
      "Une zone allumée s'arrête seule après la durée choisie (6 minutes sinon). Le programmateur n'arrose qu'une zone à la fois et garde ses programmes. « Allumer toutes les prises » n'arrose jamais. Fermez l'application Rain Bird pendant l'ajout : le programmateur ne répond qu'à un appareil à la fois."
    ),
  },
  dlna: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "Protocole local UPnP / DLNA, sans compte : une source par lecteur"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "lecture ou pause, volume, son coupé, titre, artiste, album, pochette, position"
    ),
    writes: t(
      "lecture et pause, volume, son coupé, morceau suivant et précédent, position, aléatoire et répétition, jouer un fichier"
    ),
    note: t(
      "Pour les enceintes, amplis et lecteurs réseau sans module à eux. Une marque qui a son module (Sonos, Bose, HEOS, MusicCast…) n'est pas proposée ici. Si l'adresse IP seule ne suffit pas, donnez l'adresse complète de la description du lecteur. Beaucoup de lecteurs ne répondent pas quand ils sont en veille."
    ),
  },
  synology_dsm: {
    icon: HardDrive,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API web de DSM sur le réseau local, avec un compte administrateur du NAS"
    ),
    every: t("toutes les minutes ; volumes et disques tous les quarts d'heure"),
    reads: t(
      "processeur, mémoire, débit réseau, température, occupation et état des volumes, température et état des disques"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Créez pour Breezone un compte administrateur sans double authentification : DSM ne donne ces mesures qu'aux administrateurs. Breezone ne redémarre ni n'éteint le NAS. Après un refus, il attend une demi-heure avant de réessayer, pour que le NAS ne bloque pas son adresse."
    ),
  },
  generic_camera: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "L'URL du flux RTSP et/ou de l'image fixe de la caméra, sur le réseau local, avec son identifiant (Basic ou Digest, selon ce que la caméra demande)"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "l'image de la caméra, si elle répond, et le direct quand un flux est donné (ouvert seulement pendant qu'on le regarde)"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Une source par caméra, avec au moins une des deux URL. Hikvision : rtsp://…:554/Streaming/Channels/101 et /ISAPI/Streaming/channels/101/picture ; Dahua : /cgi-bin/snapshot.cgi ; Axis : /axis-cgi/jpg/image.cgi. Créez de préférence un utilisateur en lecture seule sur la caméra."
    ),
  },
  forecast_solar: {
    icon: CloudSun,
    tone: "bg-warning/15 text-warning",
    connection: t(
      "Service en ligne Forecast.Solar : la prévision de production selon la météo"
    ),
    every: t("toutes les 30 min"),
    reads: t(
      "puissance prévue maintenant, production prévue aujourd'hui, restant à produire et demain"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Ses panneaux (puissance, inclinaison, orientation) se règlent ici ; la prévision est faite pour la ville de l'installation."
    ),
  },
  kodi: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale de Kodi (HTTP) : sans compte"),
    every: t("toutes les 10 s"),
    reads: t("ce qui est lu, lecture ou pause, volume, son coupé"),
    writes: t(
      "volume, son coupé, lecture et pause, touches de la télécommande"
    ),
    note: t(
      "Dans Kodi, autorisez d'abord le contrôle à distance via HTTP (Paramètres › Services › Contrôle). Breezone n'allume ni n'éteint la machine de Kodi."
    ),
  },
  jellyfin: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t("API de votre serveur Jellyfin ou Emby, avec une clé API"),
    every: t("toutes les 10 s"),
    reads: t(
      "les lecteurs connectés au serveur : ce qui est lu, lecture ou pause, volume"
    ),
    writes: t(
      "volume, son coupé, lecture et pause, touches de la télécommande"
    ),
    note: t(
      "Un lecteur n'est commandé que si son application est ouverte et accepte le contrôle à distance."
    ),
  },
  bluesound: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale de BluOS : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "lecture ou pause, volume, son coupé, titre, artiste, album, pochette, position"
    ),
    writes: t(
      "lecture et pause, volume, son coupé, morceau suivant et précédent, position, préréglages et entrées"
    ),
  },
  linkplay: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale du lecteur (HTTP) : sans compte"),
    every: t("toutes les 10 s"),
    reads: t(
      "lecture ou pause, volume, son coupé, titre, artiste, album, position"
    ),
    writes: t(
      "lecture et pause, volume, son coupé, morceau suivant et précédent, position, préréglages et entrées"
    ),
  },
  devialet: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale des enceintes Devialet (IP Control) : sans compte"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "lecture ou pause, volume, son coupé, titre, artiste, album, pochette"
    ),
    writes: t(
      "lecture et pause, volume, son coupé, morceau suivant et précédent, source"
    ),
  },
  onkyo: {
    icon: Speaker,
    tone: "bg-primary/15 text-primary",
    connection: t("Protocole local eISCP de l'ampli : sans compte"),
    every: t("toutes les 20 s"),
    reads: t("marche, volume, son coupé et entrée de chaque zone"),
    writes: t(
      "allumer et mettre en veille, volume, son coupé, entrée, zone par zone"
    ),
    note: t(
      "Pour l'allumer depuis Breezone, activez la veille réseau dans les réglages de l'ampli."
    ),
  },
  huesyncbox: {
    icon: Tv,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale du boîtier, appairé avec son bouton"),
    every: t("toutes les 10 s"),
    reads: t(
      "marche, synchronisation, mode, intensité, luminosité, entrée HDMI"
    ),
    writes: t(
      "synchroniser les lumières ou non, mode, intensité, luminosité, entrée"
    ),
  },
  goecharger: {
    icon: PlugZap,
    tone: "bg-success/15 text-success",
    connection: t("API HTTP locale de la borne go-e : sans compte"),
    every: t("toutes les 15 s"),
    reads: t(
      "branché, en charge, puissance, énergie de la session et totale, intensité"
    ),
    writes: t("démarrer et arrêter la charge, intensité maximale"),
    note: t(
      "Activez d'abord « HTTP API v2 locale » dans l'application go-e (Internet, Paramètres avancés)."
    ),
  },
  keba: {
    icon: PlugZap,
    tone: "bg-success/15 text-success",
    connection: t("Protocole local UDP de la borne : sans compte"),
    every: t("toutes les 15 s"),
    reads: t(
      "branché, en charge, puissance, énergie de la session et totale, intensité"
    ),
    writes: t("démarrer et arrêter la charge, intensité maximale"),
    note: t(
      "L'interrupteur DSW1.3 de la borne doit être sur ON : il active ses fonctions UDP. Une borne à badge attend encore son badge."
    ),
  },
  evcc: {
    icon: PlugZap,
    tone: "bg-success/15 text-success",
    connection: t("API locale de votre serveur evcc"),
    every: t("toutes les 10 s"),
    reads: t(
      "ses bornes et leur mode de charge, la production solaire, le réseau et la batterie"
    ),
    writes: t(
      "démarrer et arrêter la charge, mode, intensité maximale, limite de charge du véhicule"
    ),
    note: t(
      "Ne connectez pas aussi à Breezone les compteurs et les bornes qu'evcc mesure déjà : ils compteraient deux fois."
    ),
  },
  goodwe: {
    icon: Sun,
    tone: "bg-warning/15 text-warning",
    connection: t("Protocole local de l'onduleur (UDP 8899) : sans compte"),
    every: t("toutes les 15 s"),
    reads: t("production solaire, réseau, batterie et son niveau, énergies"),
    writes: t("rien : lecture seule"),
  },
  dsmr: {
    icon: Gauge,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "Lecteur réseau du port P1 du compteur (SlimmeLezer, ser2net), en TCP"
    ),
    every: t("toutes les 10 s"),
    reads: t(
      "puissance consommée et injectée, énergie prise et rendue, phases, gaz et eau"
    ),
    writes: t("rien : lecture seule"),
    note: t(
      "Pour les compteurs néerlandais, belges et luxembourgeois. Le port P1 doit parfois être ouvert auprès du gestionnaire du réseau."
    ),
  },
  solcast: {
    icon: CloudSun,
    tone: "bg-warning/15 text-warning",
    connection: t("Service en ligne Solcast, avec la clé de votre compte"),
    every: t(
      "selon la limite de demandes par jour du compte (10 pour un compte gratuit)"
    ),
    reads: t(
      "puissance prévue maintenant, production prévue aujourd'hui, restant à produire et demain"
    ),
    writes: t("rien : lecture seule"),
  },
  tibber: {
    icon: Zap,
    tone: "bg-warning/15 text-warning",
    connection: t("API de Tibber, avec le jeton de votre compte"),
    every: t("en direct pour la puissance ; les prix, chaque jour"),
    reads: t(
      "prix de votre contrat ; avec un Tibber Pulse, puissance de la maison"
    ),
    writes: t("rien : lecture seule"),
  },
  espsomfy: {
    icon: Blinds,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale du boîtier ESPSomfy RTS : sans compte"),
    every: t("toutes les 5 s"),
    reads: t(
      "position des volets, stores et portails, inclinaison des lames, groupes"
    ),
    writes: t("ouvrir, fermer, arrêter, position, inclinaison"),
    note: t(
      "Les moteurs RTS ne répondent pas : la position est calculée par le boîtier, d'après les durées réglées dans son interface."
    ),
  },
  duco: {
    icon: Fan,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API locale de la Connectivity Board 2 de la VMC : sans compte"
    ),
    every: t("toutes les 30 s"),
    reads: t(
      "mode de ventilation, débit, CO₂, humidité et température des pièces"
    ),
    writes: t("mode de ventilation"),
  },
  tedee: {
    icon: KeyRound,
    tone: "bg-primary/15 text-primary",
    connection: t("API locale du pont Tedee, avec son jeton"),
    every: t("toutes les 10 s"),
    reads: t("verrouillée ou non, porte ouverte ou fermée, batterie"),
    writes: t("verrouiller, déverrouiller, ouvrir la porte"),
    note: t(
      "Il faut un pont Tedee Bridge : une serrure seule ne parle qu'en Bluetooth."
    ),
  },
  doorbird: {
    icon: Cctv,
    tone: "bg-primary/15 text-primary",
    connection: t(
      "API locale du visiophone, avec un utilisateur créé dans son application"
    ),
    every: t("sonnerie et mouvement en temps réel, le reste toutes les 30 s"),
    reads: t("sonnerie, mouvement, image, direct vidéo"),
    writes: t("ouvrir la porte, allumer l'éclairage de nuit"),
  },
  intex_spa: {
    icon: Thermometer,
    tone: "bg-cool/15 text-cool",
    connection: t("Protocole local du spa (Wi-Fi) : sans compte"),
    every: t("toutes les 20 s"),
    reads: t(
      "température de l'eau, consigne, chauffage, filtration, bulles, jets, désinfection, code d'erreur"
    ),
    writes: t(
      "marche, consigne, chauffage, filtration, bulles, jets, désinfection"
    ),
  },
  airthings: {
    icon: Gauge,
    tone: "bg-cool/15 text-cool",
    connection: t(
      "API officielle d'Airthings, avec un client API de votre compte"
    ),
    every: t("toutes les 5 min"),
    reads: t(
      "radon, CO₂, COV, particules, température, humidité, pression, bruit, batterie"
    ),
    writes: t("rien : lecture seule"),
  },
  hydrawise: {
    icon: Sprout,
    tone: "bg-success/15 text-success",
    connection: t("API officielle d'Hydrawise, avec la clé du compte"),
    every: t("toutes les minutes"),
    reads: t("zones et arrosage en cours"),
    writes: t("arroser une zone, arrêter l'arrosage"),
    note: t(
      "Une zone allumée s'arrête seule après la durée réglée (15 minutes sinon). « Allumer toutes les prises » n'arrose jamais."
    ),
  },
  flipr: {
    icon: Thermometer,
    tone: "bg-cool/15 text-cool",
    connection: t("Cloud de Flipr, avec le compte de son application"),
    every: t("toutes les 5 min"),
    reads: t(
      "température de l'eau, pH, chlore, redox, batterie ; état et mode de la prise Hub"
    ),
    writes: t("allumer et éteindre la prise Hub, son mode"),
    note: t("L'analyseur ne mesure l'eau que quelques fois par jour."),
  },
  iopool: {
    icon: Thermometer,
    tone: "bg-cool/15 text-cool",
    connection: t("API officielle d'iopool, avec la clé de son application"),
    every: t("toutes les 5 min"),
    reads: t(
      "température de l'eau, pH, redox, durée de filtration conseillée, action à faire"
    ),
    writes: t("rien : lecture seule"),
  },
  meteo_france: {
    icon: CloudSun,
    tone: "bg-cool/15 text-cool",
    connection: t("Service en ligne de Météo-France, sans compte"),
    every: t("toutes les 5 min"),
    reads: t("pluie dans l'heure, vigilance du département"),
    writes: t("rien : lecture seule"),
    note: t(
      "En France seulement. La pluie dans l'heure ne couvre pas tout le territoire."
    ),
  },
}

function Tile({
  label,
  value,
  sub,
}: {
  label: string
  value: ReactNode
  sub?: string
}) {
  return (
    <div className="rounded-2xl bg-muted/60 px-3 py-2.5">
      <div className="text-xs text-muted-foreground">{label}</div>
      <div className="font-medium">{value}</div>
      {sub && <div className="text-xs text-muted-foreground">{sub}</div>}
    </div>
  )
}

function ModuleHead({
  icon,
  tone,
  brand,
  name,
  sub,
  actions,
  onRename,
}: {
  icon: ReactNode
  tone: string
  /** The module whose brand's logo stands for it, when Breezone knows one. */
  brand?: string
  name: string
  sub: string
  actions?: ReactNode
  /** Makes the name editable (a pencil beside it). */
  onRename?: (name: string) => void
}) {
  const [draft, setDraft] = useState<string | null>(null)
  const save = () => {
    const next = draft?.trim()
    if (next && next !== name) onRename?.(next)
    setDraft(null)
  }
  const title =
    draft !== null ? (
      <form
        className="flex items-center gap-1.5"
        onSubmit={(e) => {
          e.preventDefault()
          save()
        }}
      >
        <Input
          autoFocus
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => e.key === "Escape" && setDraft(null)}
          aria-label={t("Nom du module")}
          className="h-9 max-w-xs font-heading text-lg font-semibold"
        />
        <Button type="submit" size="icon" aria-label={t("Enregistrer")}>
          <Check />
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          aria-label={t("Annuler")}
          onClick={() => setDraft(null)}
        >
          <X />
        </Button>
      </form>
    ) : (
      <h2 className="flex items-center gap-2 font-heading text-xl font-semibold">
        {name}
        {onRename && (
          <button
            type="button"
            onClick={() => setDraft(name)}
            aria-label={t("Renommer « {name} »", { name })}
            className="text-muted-foreground hover:text-foreground"
          >
            <Pencil className="size-4" />
          </button>
        )}
      </h2>
    )
  return (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <div className="flex min-w-0 items-center gap-3">
        <BrandTile
          id={brand}
          className="size-11 rounded-2xl"
          logoClassName="size-6"
          tone={tone}
          fallback={icon}
        />
        <div className="min-w-0">
          {title}
          <div className="text-sm text-muted-foreground">{sub}</div>
        </div>
      </div>
      {actions && <div className="flex flex-wrap gap-2">{actions}</div>}
    </div>
  )
}

/** Who sets the charging current: Breezone, or the charger's own dynamic mode. */
function CurrentOwner({ charger }: { charger: DeviceView }) {
  const qc = useQueryClient()
  const set = useMutation({
    mutationFn: (on: boolean) =>
      api.act(charger.id, "ev.charger", "set_auto_limit", { on }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  const auto = charger.state?.auto_limit === true
  const choices = [
    {
      on: false,
      icon: Home,
      title: "Breezone",
      text: t(
        "Breezone désactive le mode dynamique de la borne et règle lui-même l'intensité."
      ),
    },
    {
      on: true,
      icon: PlugZap,
      title: t("La borne (mode dynamique V2C)"),
      text: t(
        "Breezone ne fait que lire : utile si la borne a déjà sa pince de mesure et que ses réglages vous conviennent."
      ),
    },
  ]
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Qui règle l'intensité ?")}</CardTitle>
        <CardDescription>
          {t(
            "La Trydan a son propre mode solaire (« dynamique ») : un seul des deux doit piloter."
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-2.5 sm:grid-cols-2">
        {choices.map((c) => (
          <button
            key={c.title}
            type="button"
            role="radio"
            aria-checked={auto === c.on}
            disabled={set.isPending || !charger.available}
            onClick={() => auto !== c.on && set.mutate(c.on)}
            className={cn(
              "flex flex-col items-start gap-1.5 rounded-2xl border p-3.5 text-left transition-colors disabled:opacity-60",
              auto === c.on
                ? "border-transparent bg-primary/12 ring-2 ring-primary"
                : "hover:bg-muted/60"
            )}
          >
            <c.icon
              className={cn(
                "size-5",
                auto === c.on ? "text-primary" : "text-muted-foreground"
              )}
            />
            <b className="text-sm">{c.title}</b>
            <span className="text-xs text-muted-foreground">{c.text}</span>
          </button>
        ))}
      </CardContent>
    </Card>
  )
}

/** The devices of a source, with its Thread networks and the map of its network when it has one. */
function WithNetwork({
  gateway,
  devices,
  children,
}: {
  gateway?: DeviceView
  devices: DeviceView[]
  children: ReactNode
}) {
  if (!gateway) return children
  return (
    <>
      {holdsThread(gateway) && <ThreadCard />}
      {children}
      <NetworkView gateway={gateway} devices={devices} />
    </>
  )
}

/** A Zigbee network whose coordinator is a radio of the adapter. */
type AdapterZigbee = {
  network: ZigbeeNetwork
  /** The radio chip of its coordinator (`CC2652P7`). */
  chip?: string
  /** The network map (the module's `network.mesh` device). */
  gateway?: DeviceView
  /** The Zigbee bridge, to open the network to new devices. */
  bridge?: DeviceView
  devices: DeviceView[]
}

/**
 * On the page of a radio adapter, a tab per network its radios carry: each Zigbee network (one per
 * coordinator) and Thread (Matter on its border router), each with how to add a device, its
 * devices and its map.
 */
function AdapterNetworks({
  zigbee,
  thread,
  threadDevices,
  all,
  rooms,
}: {
  zigbee: AdapterZigbee[]
  /** The Matter server, whose Thread devices are those of the border router. */
  thread?: DeviceView
  threadDevices: DeviceView[]
  all: DeviceView[]
  rooms: Room[]
}) {
  // Zigbee first; chosen once all are known (they load one after the other).
  const [tab, setTab] = useState<string>()
  const shownZigbee = zigbee.filter((z) => z.gateway)
  if (shownZigbee.length === 0 && !thread) return null
  const devicesCard = (
    title: string,
    devices: DeviceView[],
    empty: string,
    add?: ReactNode
  ) => (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
        <div className="grid gap-1.5">
          <CardTitle>{title}</CardTitle>
          <CardDescription>
            {t("Nommez chaque appareil et choisissez sa pièce.")}
          </CardDescription>
        </div>
        {add}
      </CardHeader>
      <CardContent className="grid gap-2">
        {devices.length === 0 ? (
          <p className="text-sm text-muted-foreground">{empty}</p>
        ) : (
          devices.map((x) => (
            <DeviceRow key={x.id} device={x} devices={all} rooms={rooms} />
          ))
        )}
      </CardContent>
    </Card>
  )
  const several = shownZigbee.length > 1
  const tabOf = (z: AdapterZigbee) => `zigbee-${z.network.id}`
  return (
    <Tabs
      value={tab ?? (shownZigbee[0] ? tabOf(shownZigbee[0]) : "thread")}
      onValueChange={setTab}
      className="gap-4"
    >
      <TabsList>
        {shownZigbee.map((z) => (
          <TabsTrigger key={z.network.id} value={tabOf(z)}>
            {several && z.chip
              ? t("Zigbee {chip} · {n}", { chip: z.chip, n: z.devices.length })
              : t("Zigbee · {n}", { n: z.devices.length })}
          </TabsTrigger>
        ))}
        {thread && (
          <TabsTrigger value="thread">
            {t("Thread · {n}", { n: threadDevices.length })}
          </TabsTrigger>
        )}
      </TabsList>
      {shownZigbee.map((z) => (
        <TabsContent key={z.network.id} value={tabOf(z)} className="grid gap-4">
          {z.bridge ? (
            <ZigbeePairCard bridge={z.bridge} title={t("Appareils Zigbee")}>
              {z.devices.length === 0 ? (
                <p className="text-sm text-muted-foreground">
                  {t("Aucun appareil Zigbee pour l'instant.")}
                </p>
              ) : (
                z.devices.map((x) => (
                  <DeviceRow
                    key={x.id}
                    device={x}
                    devices={all}
                    rooms={rooms}
                  />
                ))
              )}
            </ZigbeePairCard>
          ) : (
            devicesCard(
              t("Appareils Zigbee"),
              z.devices,
              t("Aucun appareil Zigbee pour l'instant.")
            )
          )}
          <NetworkView
            gateway={z.gateway!}
            devices={all.filter((x) => x.source_id === z.gateway!.source_id)}
          />
        </TabsContent>
      ))}
      {thread && (
        <TabsContent value="thread" className="grid gap-4">
          {devicesCard(
            t("Appareils Thread"),
            threadDevices,
            t(
              "Aucun appareil Matter en Thread pour l'instant : ajoutez-en avec son code Matter."
            ),
            <AddNetworkDevice gateway={thread} />
          )}
          {holdsThread(thread) && <ThreadCard />}
          <NetworkView
            gateway={thread}
            devices={all.filter((x) => x.source_id === thread.source_id)}
          />
        </TabsContent>
      )}
    </Tabs>
  )
}

/** Where the hardware of a module is reached, with a pencil to change it. */
function AddressField({
  host,
  pending,
  onSave,
}: {
  host: string
  pending: boolean
  onSave: (host: string) => Promise<unknown>
}) {
  const [draft, setDraft] = useState<string | null>(null)
  if (draft === null)
    return (
      <span className="tabular flex min-w-40 flex-1 items-center justify-between gap-2 rounded-2xl bg-muted/60 px-3 py-2 font-mono text-sm text-primary">
        <span className="min-w-0 truncate">{host || "–"}</span>
        <button
          type="button"
          onClick={() => setDraft(host)}
          aria-label={t("Changer l'adresse")}
          title={t("Changer l'adresse")}
          className="text-muted-foreground hover:text-foreground"
        >
          <Pencil className="size-4" />
        </button>
      </span>
    )
  const next = draft.trim()
  const save = () => {
    if (next === host) return setDraft(null)
    // Refused, it stays to be corrected.
    onSave(next).then(
      () => setDraft(null),
      () => {}
    )
  }
  return (
    <form
      className="flex min-w-40 flex-1 items-center gap-1.5"
      onSubmit={(e) => {
        e.preventDefault()
        if (next && !pending) save()
      }}
    >
      <Input
        autoFocus
        value={draft}
        disabled={pending}
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={(e) => e.key === "Escape" && setDraft(null)}
        aria-label={t("Adresse IP ou nom")}
        className="h-9 flex-1 font-mono text-sm"
      />
      <Button
        type="submit"
        size="icon"
        disabled={!next || pending}
        aria-label={t("Enregistrer")}
      >
        {pending ? <Loader2 className="animate-spin" /> : <Check />}
      </Button>
      <Button
        type="button"
        variant="ghost"
        size="icon"
        disabled={pending}
        aria-label={t("Annuler")}
        onClick={() => setDraft(null)}
      >
        <X />
      </Button>
    </form>
  )
}

function SourceDetail({
  source,
  devices,
  all,
  rooms,
  accounts,
  onSearch,
}: {
  source: SourceView
  devices: DeviceView[]
  all: DeviceView[]
  rooms: Room[]
  accounts: AccountView[]
  onSearch: () => void
}) {
  const manifestOf = useManifests()
  const qc = useQueryClient()
  const refresh = useMutation({
    mutationFn: () => api.refreshSource(source.id),
    onSuccess: (s) => {
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      if (s.status.state === "online")
        toast.success(t("« {name} » répond", { name: s.name }))
      else toast.error(s.status.last_error ?? t("Injoignable"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const known = typeof source.config.device_id === "string"
  const locate = useMutation({
    mutationFn: () => api.locateSource(source.id),
    onSuccess: (s) => {
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      if (s.moved)
        toast.success(
          t("« {name} » retrouvé à {host}", {
            name: s.name,
            host: String(s.config.host),
          })
        )
      else if (s.status.state === "online")
        toast.success(
          t("« {name} » répond à la même adresse", { name: s.name })
        )
      else if (s.seen?.paired === false)
        toast.error(
          t(
            "« {name} » s'annonce comme non appairé : il a été réinitialisé. Retirez ce module, puis appairez-le de nouveau avec son code.",
            { name: s.name }
          )
        )
      else if (s.seen)
        toast.error(
          t(
            "« {name} » s'annonce bien à {host} mais refuse les connexions : redémarrez-le (coupure de courant), puis réessayez.",
            { name: s.name, host: s.seen.host }
          )
        )
      else
        toast.error(t("« {name} » introuvable sur le réseau", { name: s.name }))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const remove = useMutation({
    mutationFn: async () => {
      // Its account first: connected, it would bring the module back.
      if (own?.connected) {
        await api.deleteAccount(own.kind)
        // Some take their source with them.
        const left = await api.sources()
        if (!left.some((x) => x.id === source.id)) return
      }
      await api.deleteSource(source.id)
    },
    onSuccess: () => {
      toast.success(t("« {name} » retiré", { name: source.name }))
      qc.invalidateQueries({ queryKey: ["accounts"] })
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  // The raw answers of the hardware, as a file to send for support.
  const diagnostic = useMutation({
    mutationFn: () => api.sourceDiagnostic(source.id),
    onSuccess: (data) => {
      const blob = new Blob([JSON.stringify(data, null, 2)], {
        type: "application/json",
      })
      const a = document.createElement("a")
      a.href = URL.createObjectURL(blob)
      a.download = `breezone-diagnostic-${source.driver}-${source.id}.json`
      a.click()
      URL.revokeObjectURL(a.href)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const takeRooms = useMutation({
    mutationFn: () => api.takeRooms(source.id),
    onSuccess: (r) => {
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["rooms"] })
      toast.success(
        r.placed === 0 && r.created.length === 0
          ? t("Tous les objets ont déjà une pièce")
          : t("{placed} objet(s) rangé(s), {created} pièce(s) créée(s)", {
              placed: r.placed,
              created: r.created.length,
            })
      )
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const d = DRIVER[source.driver]
  const Icon = d?.icon ?? Zap
  const host = typeof source.config.host === "string" ? source.config.host : ""
  const zigbeeStarting = useZigbeeStarting(
    !!host && source.status.state !== "online"
  )(source)
  const lostCoordinator = useLostCoordinator(source)
  const status = shown(source.status, zigbeeStarting)
  const manifest = manifestOf(source.driver)
  // Reached by a linked account or an online service: no address of its own.
  const cloud = withAccount(manifest)
  const own = cloud ? accounts.find((a) => a.kind === source.driver) : undefined
  // The accounts of its maker that this local module can use.
  const helpers = accounts.filter((a) =>
    manifest?.requires?.accounts?.includes(a.kind)
  )
  const charger = devices.find((x) => x.traits.includes("ev.charger@1"))
  const mesh = devices.find((x) => x.traits.includes("network.mesh@1"))
  // Zigbee devices are added from the bridge's page, and from that of the adapter it uses.
  // A radio adapter (an SMLIGHT SLZB): Zigbee is turned on, and used, from its page too.
  const radioAdapter = devices.find((x) => x.traits.includes("radio.adapter@1"))
  const zigbeeSetup = useQuery({
    queryKey: ["zigbee-setup"],
    queryFn: api.zigbeeSetup,
    refetchOnWindowFocus: false,
    enabled: !!radioAdapter,
  })
  // On a bridge's page, its own network; on the adapter's page, those of its radios, below.
  const zigbee = radioAdapter
    ? undefined
    : devices.find(
        (x) =>
          x.traits.includes("zigbee.bridge@1") && x.available && x.can_control
      )
  // The Matter devices on the Thread network of its border router, when Matter uses it.
  const sources = useQuery({
    queryKey: ["sources"],
    queryFn: api.sources,
    enabled: !!radioAdapter,
  })
  // The Zigbee networks whose coordinator is a radio of this adapter, each with its module.
  const zigbeeNetworks: AdapterZigbee[] =
    radioAdapter && host
      ? (zigbeeSetup.data?.networks ?? [])
          .filter(
            (n) =>
              n.configured && n.coordinator && hostOf(n.coordinator) === host
          )
          .map((n) => {
            const own = sources.data?.find(
              (x) => x.driver === "zigbee2mqtt" && x.config.host === n.host
            )
            const of = own ? all.filter((x) => x.source_id === own.id) : []
            const port = Number(n.coordinator!.match(/:(\d+)$/)?.[1] ?? 6638)
            const radio =
              radioAdapter.state?.[`radio${(port - 6638) / 1000 + 1}`]
            return {
              network: n,
              chip: typeof radio === "string" ? radio : undefined,
              gateway: of.find((x) => x.traits.includes("network.mesh@1")),
              bridge: of.find(
                (x) =>
                  x.traits.includes("zigbee.bridge@1") &&
                  x.available &&
                  x.can_control
              ),
              devices: of.filter(
                (x) =>
                  !x.traits.includes("zigbee.bridge@1") &&
                  !x.traits.includes("network.mesh@1")
              ),
            }
          })
      : []
  const matterSource = sources.data?.find((x) => x.driver === "matter")
  const threadAddress = radioAdapter?.state?.thread_address
  const matterGateway =
    !!threadAddress &&
    matterSource?.config.thread_border_router === threadAddress
      ? all.find(
          (x) =>
            x.source_id === matterSource.id &&
            x.traits.includes("network.mesh@1")
        )
      : undefined
  const threadNodes = new Set(
    (Array.isArray(matterGateway?.state?.nodes)
      ? (matterGateway.state.nodes as { ref?: string; network?: string }[])
      : []
    )
      .filter((n) => n.network === "thread" && n.ref)
      .map((n) => n.ref)
  )
  const threadDevices = matterGateway
    ? all.filter(
        (x) =>
          x.source_id === matterGateway.source_id &&
          x.id !== matterGateway.id &&
          threadNodes.has(String(x.reference).split("/")[0])
      )
    : []
  // A module that reaches no address of its own (a camera by its URLs, a table of ambience).
  const addressed =
    !cloud && (manifest?.config ?? []).some((f) => f.name === "host")
  // The hardware's own settings page, when it has one (an SLZB, a Shelly…).
  const webUi =
    manifest?.web_ui && host && /^[\w.:[\]-]+$/.test(host)
      ? manifest.web_ui.replace("{host}", host)
      : undefined
  const rename = useMutation({
    mutationFn: (name: string) =>
      api.updateSource(source.id, {
        driver: source.driver,
        name,
        enabled: source.enabled,
        config: source.config,
      }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["sources"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  // The server reads the module at its new address before it answers.
  const move = useMutation({
    mutationFn: (next: string) =>
      api.updateSource(source.id, {
        driver: source.driver,
        name: source.name,
        enabled: source.enabled,
        config: { ...source.config, host: next },
      }),
    onSuccess: (s) => {
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      if (s.status.state === "online")
        toast.success(t("« {name} » répond", { name: s.name }))
      else toast.error(s.status.last_error ?? t("Injoignable"))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <>
      <ModuleHead
        icon={<Icon className="size-5" />}
        tone={d?.tone ?? "bg-muted text-muted-foreground"}
        brand={source.driver}
        name={source.name}
        onRename={(name) => rename.mutate(name)}
        sub={[
          modelDetail(source),
          devices.length === 1
            ? t("1 appareil")
            : t("{n} appareils", { n: devices.length }),
        ]
          .filter(Boolean)
          .join(" · ")}
        actions={
          <Confirm
            title={t("Retirer « {name} » ?", { name: source.name })}
            description={
              own
                ? t(
                    "Ses appareils disparaissent de Breezone, avec leurs réglages, et son compte est oublié. Le matériel n'est pas modifié."
                  )
                : t(
                    "Ses appareils disparaissent de Breezone, avec leurs réglages. Le matériel n'est pas modifié."
                  )
            }
            onConfirm={() => remove.mutate()}
          >
            <Button variant="outline" className="text-destructive">
              <Trash2 /> {t("Retirer")}
            </Button>
          </Confirm>
        }
      />
      <Card className="rounded-3xl">
        <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
          <div>
            <CardTitle>{t("Connexion")}</CardTitle>
            {d && <CardDescription>{d.connection}</CardDescription>}
          </div>
          <StateBadge status={status} />
        </CardHeader>
        <CardContent className="grid gap-4">
          <div className="grid gap-1.5">
            {addressed && (
              <span className="text-xs text-muted-foreground">
                {t("Adresse IP ou nom")}
              </span>
            )}
            <div className="flex flex-wrap gap-2">
              {addressed && (
                <>
                  <AddressField
                    key={source.id}
                    host={host}
                    pending={move.isPending}
                    onSave={(next) => move.mutateAsync(next)}
                  />
                  <Button
                    variant="outline"
                    disabled={locate.isPending}
                    onClick={() =>
                      // The Matter server is looked for on Breezone's own machine.
                      known || source.driver === "matter"
                        ? locate.mutate()
                        : onSearch()
                    }
                  >
                    {locate.isPending ? (
                      <Loader2 className="animate-spin" />
                    ) : (
                      <Search />
                    )}
                    {t("Rechercher")}
                  </Button>
                </>
              )}
              <Button
                variant="outline"
                onClick={() => refresh.mutate()}
                disabled={refresh.isPending}
              >
                <RefreshCw
                  className={refresh.isPending ? "animate-spin" : ""}
                />{" "}
                {t("Tester")}
              </Button>
              <Button
                variant="outline"
                onClick={() => diagnostic.mutate()}
                disabled={diagnostic.isPending}
                title={t(
                  "Ce que le matériel dit de lui-même, pour comprendre un comportement : sans aucun secret"
                )}
              >
                {diagnostic.isPending ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <Download />
                )}
                {t("Diagnostic")}
              </Button>
              {webUi && (
                <Button variant="outline" asChild>
                  <a href={webUi} target="_blank" rel="noreferrer">
                    <ExternalLink />
                    {t("Son interface web")}
                  </a>
                </Button>
              )}
            </div>
          </div>
          <div className="grid grid-cols-2 gap-2 md:grid-cols-4">
            <Tile label={t("État")} value={STATE_LABEL[status.state]} />
            <Tile label={t("Firmware")} value={source.status.firmware ?? "–"} />
            <Tile
              label={t("Dernier relevé")}
              value={relativeTime(source.status.last_seen)}
            />
            <Tile label={t("Relevé")} value={d?.every ?? "–"} />
          </div>
          {zigbeeStarting && (
            <p className="flex items-center gap-2 text-sm text-muted-foreground">
              <Loader2 className="size-4 animate-spin" />
              {t(
                "Le réseau Zigbee démarre : Zigbee2MQTT rejoint son coordinateur et, la première fois, crée le réseau. Cela prend environ une minute."
              )}
            </p>
          )}
          {lostCoordinator ? (
            <p className="text-sm text-destructive">
              {t(
                "Zigbee2MQTT ne répond pas : son coordinateur ({coordinator}) est sans doute injoignable. Vérifiez qu'il est allumé et sur le réseau ; Zigbee2MQTT réessaie de lui-même.",
                { coordinator: lostCoordinator }
              )}
            </p>
          ) : (
            status.state !== "online" &&
            status.last_error && (
              <p className="text-sm text-destructive">{status.last_error}</p>
            )
          )}
        </CardContent>
      </Card>
      {own && <AccountCard a={own} title={t("Compte")} removable={false} />}
      {helpers.map((a) => (
        <AccountCard
          key={a.kind}
          a={a}
          title={t("Compte {name}", { name: kindOf(a, undefined).title })}
        />
      ))}
      <RealtimeCard devices={devices} />
      {charger && <CurrentOwner charger={charger} />}
      {manifest?.cloud && <TwinsCard sourceId={source.id} />}
      {!manifest?.cloud && radioAdapter && <IgnoredCard sourceId={source.id} />}
      {!cloud && <ModuleSettingsCard key={source.id} source={source} />}
      {has(manifest, "schedules") && (
        <HardwareSchedulesCard sourceId={source.id} devices={devices} />
      )}
      {radioAdapter && <AdapterCard adapter={radioAdapter} />}
      {radioAdapter && host && (
        <RadiosCard
          host={host}
          adapter={radioAdapter}
          zigbeeDevices={Object.fromEntries(
            zigbeeNetworks.map((z) => [z.network.id, z.devices.length])
          )}
          threadDevices={threadDevices.length}
        />
      )}
      {zigbee && !radioAdapter && <ZigbeePairCard bridge={zigbee} />}
      {mesh && host && <ZigbeeCoordinatorCard host={host} />}
      {manifest?.settings?.map((b, i) => (
        <SettingsBlock key={i} block={b} devices={devices} />
      ))}
      {has(manifest, "unlock") && (
        <RensonKey
          sourceId={source.id}
          unlocked={devices.some((x) => x.state?.sensors === true)}
        />
      )}
      {radioAdapter ? (
        <AdapterNetworks
          zigbee={zigbeeNetworks}
          thread={matterGateway}
          threadDevices={threadDevices}
          all={all}
          rooms={rooms}
        />
      ) : (
        <WithNetwork gateway={mesh} devices={devices}>
          <Card className="rounded-3xl">
            <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
              <div className="grid gap-1.5">
                <CardTitle>{t("Appareils")}</CardTitle>
                <CardDescription>
                  {devices.some((x) => x.traits.includes("energy.power@1"))
                    ? t(
                        "Nommez chaque appareil et dites ce que mesure chaque voie : la page Énergie s'en sert."
                      )
                    : t("Nommez chaque appareil et choisissez sa pièce.")}
                </CardDescription>
              </div>
              {mesh && <AddNetworkDevice gateway={mesh} />}
              {has(manifest, "rooms") && devices.length > 0 && (
                <Button
                  variant="outline"
                  size="sm"
                  disabled={takeRooms.isPending}
                  onClick={() => takeRooms.mutate()}
                >
                  {takeRooms.isPending ? (
                    <Loader2 className="animate-spin" />
                  ) : (
                    <House />
                  )}
                  {t("Reprendre les pièces de son application")}
                </Button>
              )}
            </CardHeader>
            <CardContent className="grid gap-2">
              {devices.length === 0 ? (
                <p className="text-sm text-muted-foreground">
                  {t("Aucun appareil lu pour l'instant.")}
                </p>
              ) : (
                devices.map((x) => (
                  <DeviceRow
                    key={x.id}
                    device={x}
                    devices={all}
                    rooms={rooms}
                  />
                ))
              )}
              {!manifest?.cloud && <IgnoredRows sourceId={source.id} />}
            </CardContent>
          </Card>
        </WithNetwork>
      )}
      {d && (
        <Card className="rounded-3xl">
          <CardHeader>
            <CardTitle>{t("Ce que fait le module")}</CardTitle>
          </CardHeader>
          <CardContent className="grid gap-0 divide-y text-sm">
            <div className="flex gap-4 py-2.5">
              <b className="w-14 shrink-0">{t("Lu")}</b>
              <span className="text-muted-foreground">{d.reads}</span>
            </div>
            <div className="flex gap-4 py-2.5">
              <b className="w-14 shrink-0">{t("Écrit")}</b>
              <span className="text-muted-foreground">{d.writes}</span>
            </div>
          </CardContent>
        </Card>
      )}
      {d?.note && (
        <p className="rounded-2xl border border-dashed px-4 py-3 text-sm text-muted-foreground">
          {d.note}
        </p>
      )}
    </>
  )
}

/** Airzone, built in: its installations and the Airzone account (given by the settings page). */
function AirzoneDetail({ children }: { children: ReactNode }) {
  const status = useQuery({ queryKey: ["status"], queryFn: api.status })
  // Installations shared by another Breezone server are not reached by this module.
  const installations = (status.data ?? []).filter((i) => !i.node)
  const zones = installations.reduce((n, i) => n + i.zones.length, 0)
  return (
    <>
      <ModuleHead
        icon={<AirVent className="size-5" />}
        brand="airzone"
        tone="bg-heat/15 text-heat"
        name="Airzone"
        sub={[
          t("Confort thermique · intégré à Breezone"),
          installations.length === 1
            ? t("1 installation")
            : t("{n} installations", { n: installations.length }),
          zones ? t("{n} zones", { n: zones }) : null,
        ]
          .filter(Boolean)
          .join(" · ")}
      />
      <div>{children}</div>
    </>
  )
}

/** The family of a kind: a cloud device is only the twin of a local device of the same one. */
function family(kind: string) {
  if (["shutter", "window", "door", "cover"].includes(kind)) return "cover"
  if (["light", "switch.relay"].includes(kind)) return "onoff"
  return kind
}

/** The last reading of a device, short, to tell it apart in a list. */
function reading(s: Record<string, unknown> | null | undefined) {
  if (!s) return null
  return (
    [
      typeof s.position === "number" ? `${s.position} %` : null,
      typeof s.on === "boolean" ? (s.on ? t("allumé") : t("éteint")) : null,
      wattsOf(s.power),
      kwhOf(s.energy_in),
    ]
      .filter(Boolean)
      .join(" · ") || null
  )
}

/** The devices of a local module left out by hand, and the way to bring one back. */
function useIgnored(sourceId: number) {
  const qc = useQueryClient()
  const view = useQuery({
    queryKey: ["twins", sourceId],
    queryFn: () => api.sourceTwins(sourceId),
    refetchInterval: 60_000,
  })
  const restore = useMutation({
    mutationFn: (reference: string) =>
      api.setSourceTwin(sourceId, { reference, choice: "auto" }),
    onSuccess: (v) => {
      qc.setQueryData(["twins", sourceId], v)
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const ignored = (view.data?.devices ?? []).filter(
    (d) => d.status === "ignored"
  )
  return { ignored, restore }
}

/** The devices left out, greyed at the end of the module's list, each to bring back. */
function IgnoredRows({ sourceId }: { sourceId: number }) {
  const { ignored, restore } = useIgnored(sourceId)
  return ignored.map((d) => (
    <div
      key={d.reference}
      className="flex flex-wrap items-center gap-3 rounded-2xl border border-dashed p-3"
    >
      <div className="min-w-0 flex-1 opacity-60">
        <div className="flex items-center gap-2">
          <EyeOff className="size-4 shrink-0 text-muted-foreground" />
          <span className="truncate font-medium">{d.name}</span>
        </div>
        <div className="tabular text-xs text-muted-foreground">
          {[t("Ignoré"), reading(d.state)].filter(Boolean).join(" · ")}
        </div>
      </div>
      <Button
        variant="outline"
        size="sm"
        title={t("Rétabli, il revient sans son ancien historique.")}
        disabled={restore.isPending}
        onClick={() => restore.mutate(d.reference)}
      >
        {restore.isPending && restore.variables === d.reference ? (
          <Loader2 className="animate-spin" />
        ) : (
          <Undo2 />
        )}
        {t("Rétablir")}
      </Button>
    </div>
  ))
}

/** The devices left out of a module whose devices are listed by network, in a card of their own. */
function IgnoredCard({ sourceId }: { sourceId: number }) {
  const { ignored } = useIgnored(sourceId)
  if (ignored.length === 0) return null
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Appareils ignorés")}</CardTitle>
        <CardDescription>
          {t(
            "Le module les voit toujours, Breezone les laisse de côté. Rétablis, ils reviennent sans leur ancien historique."
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-2">
        <IgnoredRows sourceId={sourceId} />
      </CardContent>
    </Card>
  )
}

/** The name of a device in Breezone, changed where it is shown (empty: its module's name). */
function NameField({ device }: { device: DeviceView }) {
  const qc = useQueryClient()
  const [draft, setDraft] = useState<string | null>(null)
  const save = useMutation({
    mutationFn: (name: string) => api.updateDevice(device.id, { name }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Input
      value={draft ?? device.name}
      aria-label={t("Nom")}
      className="h-8 max-w-72 font-medium"
      onChange={(e) => setDraft(e.target.value)}
      onBlur={() => {
        if (draft !== null && draft.trim() !== device.name)
          save.mutate(draft.trim())
        setDraft(null)
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur()
      }}
    />
  )
}

/**
 * What became of each device of a cloud module: the twin of a local device (it stays driven
 * locally, the cloud only does what the local cannot), a device of its own, or ignored.
 */
function TwinsCard({ sourceId }: { sourceId: number }) {
  const qc = useQueryClient()
  const devices = useQuery({ queryKey: ["devices"], queryFn: api.devices })
  // Its device in Breezone (a device of its own only), to name it as one wishes.
  const deviceOf = (reference: string) =>
    devices.data?.find(
      (x) => x.source_id === sourceId && x.reference === reference
    )
  const twins = useQuery({
    queryKey: ["twins", sourceId],
    queryFn: () => api.sourceTwins(sourceId),
    refetchInterval: 60_000,
  })
  // How the last choice of each device ended, shown a moment by its side.
  const [outcome, setOutcome] = useState<Record<string, boolean>>({})
  const show = (reference: string, ok: boolean) => {
    setOutcome((o) => ({ ...o, [reference]: ok }))
    setTimeout(
      () =>
        setOutcome((o) => {
          const rest = { ...o }
          delete rest[reference]
          return rest
        }),
      2500
    )
  }
  const set = useMutation({
    mutationFn: (input: Parameters<typeof api.setSourceTwin>[1]) =>
      api.setSourceTwin(sourceId, input),
    onSuccess: (v, input) => {
      qc.setQueryData(["twins", sourceId], v)
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      show(input.reference, true)
    },
    onError: (e, input) => {
      toast.error(errorText(e))
      show(input.reference, false)
    },
  })
  const data = twins.data
  if (!data || data.devices.length === 0) return null
  const key = (sid: number, reference: string) => `${sid}:${reference}`
  const local = (sid: number, reference: string) =>
    data.locals.find((l) => l.source_id === sid && l.reference === reference)
  const linked = data.devices.filter((d) => d.status === "linked").length
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Rapprochement avec vos appareils")}</CardTitle>
        <CardDescription>
          {t(
            "Un appareil déjà présent en local n'est pas ajouté une seconde fois : reliez-le à son appareil local (il reste piloté en local, le cloud ne sert qu'à ce que le local ne sait pas faire), ou ignorez-le. {n} relié(s) sur {total}.",
            { n: linked, total: data.devices.length }
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-2">
        {data.devices.map((d) => {
          const twin = d.twin_of ? local(d.twin_of[0], d.twin_of[1]) : null
          const value =
            d.status === "ignored"
              ? "ignore"
              : d.status === "own"
                ? d.chosen
                  ? "own"
                  : "auto"
                : d.chosen && d.twin_of
                  ? key(d.twin_of[0], d.twin_of[1])
                  : "auto"
          const busy = set.isPending && set.variables?.reference === d.reference
          const asked = busy
            ? set.variables.choice === "link"
              ? key(set.variables.source_id!, set.variables.local!)
              : set.variables.choice
            : value
          const candidates = data.locals.filter(
            (l) => family(l.kind) === family(d.kind)
          )
          return (
            <div
              key={d.reference}
              className="flex flex-wrap items-center gap-3 rounded-2xl border p-3"
            >
              <div className="min-w-0 flex-1">
                {(() => {
                  const own = d.status === "own" ? deviceOf(d.reference) : null
                  if (!own)
                    return <div className="truncate font-medium">{d.name}</div>
                  return (
                    <>
                      <NameField device={own} />
                      {own.name !== d.name && (
                        <div className="truncate text-xs text-muted-foreground">
                          {t("Dans Netatmo : {name}", { name: d.name })}
                        </div>
                      )}
                    </>
                  )
                })()}
                <div className="text-xs text-muted-foreground">
                  {d.status === "linked" && twin
                    ? t("Même appareil que « {name} » ({source}){how}", {
                        name: twin.name,
                        source: twin.source,
                        how: d.chosen ? "" : t(", trouvé par son nom"),
                      })
                    : d.status === "ignored"
                      ? t("Ignoré")
                      : t("Appareil à part")}
                  {reading(d.state) && (
                    <span className="tabular"> · {reading(d.state)}</span>
                  )}
                </div>
              </div>
              <span
                role="status"
                className="inline-flex size-5 items-center justify-center"
              >
                {busy ? (
                  <Loader2
                    aria-label={t("Envoi en cours")}
                    className="size-4 animate-spin text-muted-foreground"
                  />
                ) : outcome[d.reference] === true ? (
                  <Check
                    aria-label={t("Appliqué")}
                    className="size-4 animate-in text-success duration-200 zoom-in-50 fade-in"
                  />
                ) : outcome[d.reference] === false ? (
                  <X
                    aria-label={t("Refusé")}
                    className="size-4 animate-in text-destructive duration-200 zoom-in-50 fade-in"
                  />
                ) : null}
              </span>
              <Select
                value={asked}
                disabled={busy}
                onValueChange={(v) => {
                  if (v === "auto" || v === "own" || v === "ignore")
                    set.mutate({ reference: d.reference, choice: v })
                  else {
                    const [sid, ...rest] = v.split(":")
                    set.mutate({
                      reference: d.reference,
                      choice: "link",
                      source_id: Number(sid),
                      local: rest.join(":"),
                    })
                  }
                }}
              >
                <SelectTrigger className="w-64">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <SelectItem value="auto">
                    {t("Automatique (par le nom)")}
                  </SelectItem>
                  {candidates.map((l) => (
                    <SelectItem
                      key={key(l.source_id, l.reference)}
                      value={key(l.source_id, l.reference)}
                    >
                      {t("Même que « {name} »", { name: l.name })}
                    </SelectItem>
                  ))}
                  <SelectItem value="own">{t("Appareil à part")}</SelectItem>
                  <SelectItem value="ignore">{t("Ignorer")}</SelectItem>
                </SelectContent>
              </Select>
            </div>
          )
        })}
      </CardContent>
    </Card>
  )
}

/** Settings › Modules: the list of modules (Airzone first), and the detail of the one chosen. */
/** An account or a service that no module's source shows: the weather, Linky, Telegram… */
function AccountPage({ a }: { a: AccountView }) {
  const qc = useQueryClient()
  const modules = useQuery({ queryKey: ["modules"], queryFn: api.modules })
  const kind = kindOf(a, modules.data)
  const remove = useMutation({
    // A service that asks nothing has nothing to forget: it is switched off.
    mutationFn: async () => {
      if (a.service) await api.setAccountEnabled(a.kind, false)
      else await api.deleteAccount(a.kind)
    },
    onSuccess: () => {
      toast.success(t("« {name} » retiré", { name: kind.title }))
      for (const key of ["accounts", "weather", "linky", "ui-pages"])
        qc.invalidateQueries({ queryKey: [key] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <>
      <ModuleHead
        icon={<kind.icon className="size-5" />}
        tone="bg-primary/15 text-primary"
        brand={a.kind}
        name={kind.title}
        sub={kind.link?.label ?? ""}
        actions={
          <Confirm
            title={t("Retirer « {name} » ?", { name: kind.title })}
            description={
              a.service
                ? kind.off
                : t(
                    "Breezone oublie ses identifiants. Ce qu'il a déjà lu reste ; ce qui en dépend s'arrête."
                  )
            }
            onConfirm={() => remove.mutate()}
          >
            <Button variant="outline" className="text-destructive">
              <Trash2 /> {t("Retirer")}
            </Button>
          </Confirm>
        }
      />
      <AccountCard
        a={a}
        title={a.service ? t("Service") : t("Compte")}
        description={kind.description}
        removable={false}
      />
    </>
  )
}

const accountDot = (a: AccountView) =>
  !a.enabled
    ? "bg-muted-foreground"
    : a.state === "error" || a.state === "expired"
      ? "bg-destructive"
      : a.state === "pending"
        ? "bg-warning"
        : "bg-success"

/** The title of a group of the menu; on a phone, the menu is a row without titles. */
function MenuTitle({ children }: { children: ReactNode }) {
  return (
    <div className="hidden px-3 pt-3 pb-1 text-xs font-medium text-muted-foreground md:block">
      {children}
    </div>
  )
}

export function ModulesTab({
  airzone,
  initial,
}: {
  /** The Airzone configuration (installations, account), given by the settings page. */
  airzone: ReactNode
  /** Module shown first ("airzone" or a source id). */
  initial?: string
}) {
  const [params, setParams] = useSearchParams()
  // Opened by the menu, or by a link that names the module or the family to add.
  const adding = params.get("new")
  const setAdding = (what: string | null) =>
    setParams((p) => {
      const next = new URLSearchParams(p)
      next.set("tab", "modules")
      if (what) next.set("new", what)
      else next.delete("new")
      return next
    })
  const sources = useQuery({ queryKey: ["sources"], queryFn: api.sources })
  const devices = useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    refetchInterval: 5000,
  })
  const rooms = useChosenRooms()
  const status = useQuery({ queryKey: ["status"], queryFn: api.status })
  const accounts = useQuery({ queryKey: ["accounts"], queryFn: api.accounts })
  const modules = useQuery({ queryKey: ["modules"], queryFn: api.modules })
  const prices = useContractModules()
  const manifestOf = useManifests()
  const zigbeeStarting = useZigbeeStarting(
    (sources.data ?? []).some(
      (s) => s.status.state !== "online" && typeof s.config.host === "string"
    )
  )

  if (sources.isLoading) return <Skeleton className="h-48 rounded-3xl" />
  const all = devices.data ?? []
  const list = sources.data ?? []
  const wanted = params.get("module") ?? initial ?? "airzone"
  // The sources of a module shown together (the generic cameras) are one entry.
  const grouped = (s: SourceView) => s.driver in GROUPS
  // A source by its id, or by its module (a link that knows no source).
  const linked = list.find(
    (s) => String(s.id) === wanted || s.driver === wanted
  )
  const group =
    Object.keys(GROUPS).find((g) => wanted === groupId(g)) ??
    (linked && grouped(linked) ? linked.driver : undefined)
  const selected = group ? undefined : linked
  const browsing = wanted === "library"
  // Those in use that no source of a module shows.
  const alone = (accounts.data ?? []).filter(
    (a) =>
      a.kind !== "airzone" &&
      inUse(a) &&
      !list.some(
        (s) =>
          s.driver === a.kind ||
          manifestOf(s.driver)?.requires?.accounts?.includes(a.kind)
      )
  )
  const listed = alone.filter(
    (a) => !onlyPrices(manifestOf(a.kind)) || prices.has(a.kind)
  )
  const isService = (a: AccountView) =>
    !!manifestOf(a.kind)?.roles.includes("service")
  const account = linked ? undefined : alone.find((a) => a.kind === wanted)
  const members = group ? list.filter((s) => s.driver === group) : []
  const choose = (id: string) =>
    setParams((p) => {
      const next = new URLSearchParams(p)
      next.set("tab", "modules")
      next.set("module", id)
      next.delete("airzone")
      next.delete("new")
      return next
    })
  const accountItem = (a: AccountView) => {
    const kind = kindOf(a, modules.data)
    return item(
      a.kind,
      account?.kind === a.kind,
      <BrandTile
        id={a.kind}
        className="-mx-0.5 size-5 rounded-md"
        logoClassName="size-3.5"
        tone="text-primary"
        fallback={<kind.icon className="size-4" />}
      />,
      kind.title,
      accountDot(a)
    )
  }
  // This module's installations: those reached through another server are that server's.
  const installations = (status.data ?? []).filter((i) => !i.node)
  const airzoneOnline =
    installations.length > 0 &&
    installations.every((i) => i.connection.state === "online")
  const item = (
    id: string,
    active: boolean,
    icon: ReactNode,
    name: string,
    dot: string | null
  ) => (
    <SideMenuItem
      key={id}
      active={active}
      icon={icon}
      name={name}
      dot={dot}
      onClick={() => choose(id)}
    />
  )
  const dotOf = (s: SourceView) =>
    zigbeeStarting(s)
      ? "bg-muted-foreground"
      : s.status.state === "online"
        ? "bg-success"
        : s.status.state === "offline" || s.status.state === "error"
          ? "bg-destructive"
          : "bg-muted-foreground"

  return (
    <>
      <SideMenu
        label={t("Modules")}
        menu={
          <>
            {item(
              "library",
              browsing,
              <Library className="size-4 text-primary" />,
              t("Bibliothèque"),
              null
            )}
            <MenuTitle>{t("Appareils")}</MenuTitle>
            {item(
              "airzone",
              !selected && !group && !browsing && !account,
              <BrandTile
                id="airzone"
                className="-mx-0.5 size-5 rounded-md"
                logoClassName="size-3.5"
                tone="text-heat"
                fallback={<AirVent className="size-4" />}
              />,
              "Airzone",
              installations.length
                ? airzoneOnline
                  ? "bg-success"
                  : "bg-warning"
                : null
            )}
            {list.map((s) => {
              const Icon = DRIVER[s.driver]?.icon ?? Zap
              if (grouped(s)) {
                const same = list.filter((x) => x.driver === s.driver)
                // Once, where the first of them is.
                if (same[0].id !== s.id) return null
                const worst =
                  same.map(dotOf).find((d) => d === "bg-destructive") ??
                  same.map(dotOf).find((d) => d !== "bg-success") ??
                  "bg-success"
                return item(
                  groupId(s.driver),
                  group === s.driver,
                  <BrandTile
                    id={s.driver}
                    className="-mx-0.5 size-5 rounded-md"
                    logoClassName="size-3.5"
                    tone="text-warning"
                    fallback={<Icon className="size-4" />}
                  />,
                  `${GROUPS[s.driver].label} · ${same.length}`,
                  worst
                )
              }
              return item(
                String(s.id),
                selected?.id === s.id,
                <BrandTile
                  id={s.driver}
                  className="-mx-0.5 size-5 rounded-md"
                  logoClassName="size-3.5"
                  tone="text-warning"
                  fallback={<Icon className="size-4" />}
                />,
                s.name,
                dotOf(s)
              )
            })}
            {listed.filter((a) => !isService(a)).map(accountItem)}
            {listed.some(isService) && <MenuTitle>{t("Services")}</MenuTitle>}
            {listed.filter(isService).map(accountItem)}
            <button
              type="button"
              onClick={() => setAdding("1")}
              className="flex shrink-0 items-center gap-2.5 rounded-xl px-3 py-2.5 text-sm font-medium text-primary hover:bg-primary/10 md:w-full"
            >
              <Plus className="size-4" /> {t("Ajouter un module")}
            </button>
            <Link
              to="/import"
              className="flex shrink-0 items-center gap-2.5 rounded-xl px-3 py-2.5 text-sm text-muted-foreground hover:bg-muted/50 md:w-full"
            >
              <PackageOpen className="size-4" />
              {t("Importer depuis une autre box")}
            </Link>
          </>
        }
      >
        {browsing ? (
          <LibraryPanel />
        ) : group && members.length > 0 ? (
          <GroupDetail
            key={group}
            driver={group}
            sources={members}
            devices={all.filter((d) =>
              members.some((m) => m.id === d.source_id)
            )}
            opened={linked && grouped(linked) ? linked.id : undefined}
            adding={params.get("add") === "1"}
            head={(remove) => {
              const Icon = DRIVER[group]?.icon ?? Zap
              return (
                <ModuleHead
                  icon={<Icon className="size-5" />}
                  tone={DRIVER[group]?.tone ?? "bg-muted text-muted-foreground"}
                  brand={group}
                  name={GROUPS[group].label}
                  sub={[
                    `${brand(group)} ${manifestOf(group)?.version ?? ""}`.trim(),
                    t("{n} {item}(s)", {
                      n: members.length,
                      item: GROUPS[group].item,
                    }),
                  ].join(" · ")}
                  actions={remove}
                />
              )
            }}
          />
        ) : selected ? (
          <SourceDetail
            key={selected.id}
            source={selected}
            devices={all.filter((d) => d.source_id === selected.id)}
            all={all.filter((d) => ofThisServer(d, status.data ?? []))}
            rooms={rooms ?? []}
            accounts={accounts.data ?? []}
            onSearch={() => setAdding("1")}
          />
        ) : account ? (
          <AccountPage key={account.kind} a={account} />
        ) : (
          <AirzoneDetail>{airzone}</AirzoneDetail>
        )}
      </SideMenu>
      <AddModuleDialog
        open={!!adding}
        initial={adding ?? undefined}
        onClose={() => setAdding(null)}
        onShow={choose}
      />
    </>
  )
}
