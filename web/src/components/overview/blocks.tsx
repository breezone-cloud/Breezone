import { useContext } from "react"
import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { ChevronRight, Play, Sun } from "lucide-react"
import { toast } from "sonner"
import type {
  DashboardBlock,
  DeviceView,
  EnergyDay,
  EnergyLive,
  Routine,
  Zone,
} from "@/lib/api"
import { api, isComfortAction, isDeviceAction } from "@/lib/api"
import { GenericControls } from "@/components/generic-controls"
import { chargerStatus } from "@/lib/charger"
import { deviceType, DeviceTypeIcon } from "@/lib/device-icons"
import { errorText, formatTemp, kwh, time, watts } from "@/lib/format"
import { t, tn } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Sparkline, fieldFormat } from "@/components/sparkline"
import { WeatherCard } from "@/components/weather-card"
import { CameraCard } from "@/components/camera-card"
import {
  PriceCompact,
  PriceNow,
} from "@/components/electricity/electricity-tab"
import { usePrice, useTariff } from "@/components/electricity/hooks"
import { ZoneCard } from "@/components/zone-card"
import {
  LIGHT_BRAND,
  LightCard,
  LightPanel,
  LightRoomBlock,
  LightScenes,
  wideScenes,
} from "@/pages/lights"
import { ShutterCard, ShutterRoomBlock } from "@/pages/shutters"
import {
  House,
  isRoom,
  isUnit,
  RoomCard,
  VentilationValvesBlock,
} from "@/pages/ventilation"
import { ChargerCard, PowerCurve } from "@/pages/charging"
import {
  DaysCard,
  ForecastCard,
  SolarKpisBlock,
  TodayCurve,
} from "@/pages/solar"
import {
  ClimateDevicesBlock,
  ClimateZonesBlock,
  HeatersBlock,
} from "@/pages/dashboard"
import { ClimateDeviceCard } from "@/components/climate-device-card"
import { HeaterRoomCard } from "@/components/heaters"
import { heaterAlone, isHeater } from "@/lib/heaters"
import { SolarPanels } from "@/components/solar-panels"
import { ZoneHistory } from "@/components/zone-history"
import { AirQualityCard } from "@/components/air-quality"
import { currentUser } from "@/lib/api"
import { RoomIcon } from "@/lib/room-icons"
import { Button } from "@/components/ui/button"
import { Card, CardContent } from "@/components/ui/card"
import { Switch } from "@/components/ui/switch"
import { InternetBlock } from "./internet-block"
import { ChartBlock, VentilationRoomsChart } from "./chart-block"
import { SheddingBlock } from "@/components/shedding"
import {
  EnergyBarsBlock,
  EnergyBreakdownBlock,
  EnergyCurveBlock,
  EnergyLinesBlock,
  EnergyFlowBlock,
  EnergyKpisBlock,
  EnergyMeasuresBlock,
  EnergyPeriodContext,
  EnergySurplusBlock,
} from "./energy-blocks"
import { PERIOD_DAYS } from "@/components/energy/sections"
import {
  PlugButtonsBlock,
  PlugRemotesBlock,
  PlugTvsBlock,
  PlugVacuumsBlock,
  PlugFansBlock,
  PlugRoomBlock,
  PlugSummaryBlock,
  FavoritesBlock,
} from "@/pages/plugs"
import { useOverview } from "./context"
import { DeviceLine } from "./device-line"
import { look, TYPE_PAGE } from "./device-look"
import type { EnergyFlow, GroupConfig } from "./model"
import {
  chartSeries,
  drawsRoomTemp,
  FLOW_LABEL,
  groupDevices,
  isModuleClimate,
  measuredFlows,
  shown,
  zoneOf,
} from "./model"
import { TRAIT } from "@/lib/traits.generated"

const state = (d: DeviceView) => (d.state ?? {}) as Record<string, unknown>
const num = (v: unknown) => (typeof v === "number" ? v : null)

/** A card's tint: what dominates in it (heating, cooling, charging), nothing when all is off. */
function tint(devices: DeviceView[]) {
  const zones = devices.filter(
    (d) => d.kind === "climate.zone" && state(d).on === true
  )
  if (zones.some((d) => state(d).mode === "heating")) return "var(--heat)"
  if (zones.some((d) => state(d).mode === "cooling")) return "var(--cool)"
  if (
    devices.some(
      (d) =>
        d.kind === "ev.charger" &&
        chargerStatus(state(d) as Parameters<typeof chargerStatus>[0]) ===
          "charging"
    )
  )
    return "var(--primary)"
  return null
}

const glow = (color: string | null) =>
  color
    ? {
        backgroundImage: `radial-gradient(80% 120% at 0% 0%, color-mix(in oklch, ${color} 14%, transparent), transparent 70%)`,
      }
    : undefined

function Title({
  children,
  meta,
  to,
}: {
  children: React.ReactNode
  meta?: string | null
  to?: string
}) {
  return (
    <div className="mb-1 flex items-baseline justify-between gap-3">
      <h3 className="font-heading text-lg font-semibold">
        {to ? (
          <Link
            to={to}
            className="inline-flex items-center gap-1 hover:underline"
          >
            {children}
            <ChevronRight className="size-4" aria-hidden />
          </Link>
        ) : (
          children
        )}
      </h3>
      {meta && (
        <span className="tabular truncate text-sm text-muted-foreground">
          {meta}
        </span>
      )}
    </div>
  )
}

function GroupBlock({ config }: { config: GroupConfig }) {
  const { devices, rooms } = useOverview()
  const list = groupDevices(config, devices).filter(shown)
  const room = rooms.find((r) => r.id === config.room_id)
  const sample = devices.find(
    (d) => config.type !== undefined && deviceType(d).id === config.type
  )
  const title =
    config.type !== undefined
      ? sample
        ? deviceType(sample).label
        : t("Appareils")
      : (room?.name ?? t("Sans pièce"))
  const temps = list
    .filter((d) => deviceType(d).id === "climate")
    .map((d) => num(state(d).room_temp))
    .filter((v): v is number => v !== null)
  const meta =
    temps.length > 0
      ? temps.length > 1
        ? t("{temp} moy.", {
            temp: formatTemp(temps.reduce((a, b) => a + b, 0) / temps.length),
          })
        : formatTemp(temps[0])
      : tn(list.length, "{n} appareil", "{n} appareils")
  return (
    <Card className="h-full rounded-3xl" style={glow(tint(list))}>
      <CardContent>
        <Title
          meta={meta}
          to={
            config.type !== undefined
              ? TYPE_PAGE[config.type]
              : room && `/maison/pieces/${room.id}`
          }
        >
          {room && config.type === undefined ? (
            <span className="inline-flex items-center gap-2">
              <RoomIcon
                room={room}
                className="size-4 text-muted-foreground"
                aria-hidden
              />
              {title}
            </span>
          ) : (
            title
          )}
        </Title>
        {list.length === 0 ? (
          <p className="py-3 text-sm text-muted-foreground">
            {t("Aucun appareil.")}
          </p>
        ) : (
          list.map((d) => (
            <DeviceLine
              key={d.id}
              d={d}
              curve={config.charts?.[String(d.id)]}
            />
          ))
        )}
      </CardContent>
    </Card>
  )
}

/**
 * A remote whose buttons are pressed from the overview: each starts the automations set on it, as
 * the remote itself would (what the remote does in its own app is not asked).
 */
function RemoteCard({ device }: { device: DeviceView }) {
  const qc = useQueryClient()
  const automations = useQuery({
    queryKey: ["automations"],
    queryFn: api.automations,
    staleTime: 60_000,
    retry: false,
  })
  const press = useMutation({
    mutationFn: (button: number) =>
      api.act(device.id, "button", "press", { button, press: "single" }),
    onSuccess: (_, button) => {
      toast.success(t("Bouton {n} appuyé", { n: button }))
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["automations"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const count = Math.max(1, Number(state(device).buttons) || 1)
  const started = (n: number) =>
    (automations.data ?? [])
      .filter(
        (a) =>
          a.enabled &&
          a.triggers.some(
            (x) =>
              x.kind === "button" &&
              x.device_id === device.id &&
              (x.button == null || x.button === n) &&
              (x.press == null || x.press === "single")
          )
      )
      .map((a) => a.name)
  const usable = device.can_control && device.available
  return (
    <Card className="h-full rounded-3xl">
      <CardContent className="grid gap-3">
        <div className="flex items-center gap-2">
          <DeviceTypeIcon
            of={deviceType(device)}
            className="size-4 text-muted-foreground"
          />
          <span className="min-w-0 flex-1 truncate font-medium">
            {device.name}
          </span>
        </div>
        <div className="grid grid-cols-2 gap-2">
          {Array.from({ length: count }, (_, i) => i + 1).map((n) => {
            const names = started(n)
            return (
              <Button
                key={n}
                variant="outline"
                className="h-auto min-h-14 flex-col items-start gap-0.5 rounded-2xl px-3 py-2 text-left whitespace-normal"
                disabled={!usable || press.isPending}
                onClick={() => press.mutate(n)}
                title={
                  names.length
                    ? names.join(" · ")
                    : t("Aucun automatisme sur ce bouton")
                }
              >
                <span className="font-medium">{t("Bouton {n}", { n })}</span>
                <span className="line-clamp-2 text-xs font-normal text-muted-foreground">
                  {names.length ? names.join(" · ") : t("Aucun automatisme")}
                </span>
              </Button>
            )
          })}
        </div>
      </CardContent>
    </Card>
  )
}

/** A measure with its curve of the last 24 hours, its value large (as the figures of a page). */
function MeasureTile({ d, curve }: { d: DeviceView; curve: string }) {
  const { value, tone } = look(d)
  const history = useQuery({
    queryKey: ["device-history", d.id, 24],
    queryFn: () => api.deviceHistory(d.id, 24, 96),
    refetchInterval: 5 * 60_000,
  })
  const points = history.data?.series[curve] ?? []
  return (
    <Card className="h-full rounded-3xl">
      <CardContent className="grid h-full content-start gap-1">
        <div
          className={cn(
            "flex items-center gap-2 text-sm font-medium",
            tone ?? "text-primary"
          )}
        >
          <DeviceTypeIcon of={deviceType(d)} className="size-4" aria-hidden />
          <span className="min-w-0 truncate">{d.name}</span>
        </div>
        <div className="tabular font-heading text-3xl font-semibold">
          {d.available ? (value ?? "–") : t("Indisponible")}
        </div>
        {points.length > 1 ? (
          <Sparkline
            points={points}
            format={fieldFormat(curve)}
            className={cn("mt-2 h-14 w-full", tone ?? "text-primary")}
            label={t("Dernières 24 h")}
          />
        ) : (
          <p className="text-xs text-muted-foreground">
            {t("La courbe vient avec l'historique.")}
          </p>
        )}
      </CardContent>
    </Card>
  )
}

/** The card of a zone, with the curve of its temperature when the block asks for it (`id`). */
function ZoneBlock({
  zone,
  id,
  readOnly,
}: {
  zone: Zone
  id?: number
  readOnly: boolean
}) {
  const history = useQuery({
    queryKey: ["device-history", id, 24],
    queryFn: () => api.deviceHistory(id ?? 0, 24, 96),
    enabled: id !== undefined,
    refetchInterval: 5 * 60_000,
  })
  return (
    <ZoneCard
      zone={zone}
      readOnly={readOnly}
      trend={id !== undefined ? history.data?.series.room_temp : undefined}
    />
  )
}

/** A device driven from the overview: the card of its own page, or its line with its switch. */
function DeviceBlock({ id, curve }: { id: number; curve?: string }) {
  const { devices, installation, rooms } = useOverview()
  const qc = useQueryClient()
  const d = devices.find((x) => x.id === id)
  const toggleTrait =
    d &&
    (deviceType(d).id === "light"
      ? "light"
      : deviceType(d).id === "switch"
        ? "switch.relay"
        : deviceType(d).id === "climate"
          ? "climate.zone"
          : null)
  const act = useMutation({
    mutationFn: (on: boolean) => api.act(id, toggleTrait!, "set", { on }),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
  if (!d)
    return (
      <Card className="h-full rounded-3xl">
        <CardContent className="text-sm text-muted-foreground">
          {t("Appareil indisponible")}
        </CardContent>
      </Card>
    )
  const noop = () => {}
  const withCurve = drawsRoomTemp(d) && curve === "room_temp"
  switch (deviceType(d).id) {
    case "shutter":
    case "window":
    case "door":
      return (
        <ShutterCard
          device={d}
          selected={false}
          onSelect={noop}
          canDrive={d.can_control}
          fill
        />
      )
    case "light":
      return (
        <div className="h-full *:h-full">
          <LightCard
            light={d}
            selected={false}
            onSelect={noop}
            canDrive={d.can_control}
          />
        </div>
      )
    case "room-air":
      return (
        <div className="h-full *:h-full">
          <RoomCard
            device={d}
            demanding={false}
            selected={false}
            onSelect={noop}
            canDrive={d.can_control}
          />
        </div>
      )
    case "remote":
      return <RemoteCard device={d} />
    case "camera":
      return <CameraCard device={d} />
    case "climate": {
      if (isHeater(d))
        return (
          <HeaterRoomCard
            room={heaterAlone(d, rooms)}
            devices={devices}
            curve={withCurve}
          />
        )
      const ref = d.reference as { system_id?: number; zone_id?: number }
      const zone = installation?.zones.find(
        (z) => z.system_id === ref.system_id && z.zone_id === ref.zone_id
      )
      if (zone)
        return (
          <div className="h-full *:h-full">
            <ZoneBlock
              zone={zone}
              id={withCurve ? d.id : undefined}
              readOnly={!d.can_control}
            />
          </div>
        )
      if (isModuleClimate(d))
        return (
          <ClimateDeviceCard
            device={d}
            sensors={devices.filter(
              (x) =>
                x.source === d.source &&
                x.source_id === d.source_id &&
                x.kind === "generic.sensor"
            )}
          />
        )
      break
    }
  }
  if (curve) return <MeasureTile d={d} curve={curve} />
  // A kind this version does not know, a speaker or a TV: its controls as its traits describe them.
  if (["other", "speaker", "tv"].includes(deviceType(d).id))
    return (
      <Card className="h-full min-w-0 rounded-3xl">
        {/* One column that may shrink: a long name is cut, not the card. */}
        <CardContent className="grid min-w-0 grid-cols-1 gap-3">
          <DeviceLine d={d} />
          <GenericControls d={d} />
        </CardContent>
      </Card>
    )
  const on = state(d).on === true
  return (
    <Card className="h-full rounded-3xl" style={glow(tint([d]))}>
      <CardContent className="flex items-center gap-3">
        <div className="min-w-0 flex-1">
          <DeviceLine d={d} />
        </div>
        {toggleTrait && (
          <Switch
            checked={on}
            disabled={!d.can_control || !d.available}
            loading={act.isPending}
            onCheckedChange={(v) => act.mutate(v)}
            aria-label={d.name}
          />
        )}
      </CardContent>
    </Card>
  )
}

/** What an energy flow is now: its value, a word on it, its colour. */
function figure(
  flow: EnergyFlow,
  live: EnergyLive | undefined,
  today: EnergyDay | undefined
) {
  const f = {
    solar: live?.solar,
    home: live?.home,
    battery: live?.battery,
    grid: live?.grid,
  }
  const v = f[flow] ?? null
  const sub =
    flow === "solar"
      ? today?.totals.production != null
        ? t("{kwh} aujourd'hui", { kwh: kwh(today.totals.production) })
        : null
      : flow === "home"
        ? f.solar && f.home
          ? t("{n} % solaire", {
              n: Math.round((Math.min(f.solar, f.home) / f.home) * 100),
            })
          : null
        : flow === "battery"
          ? v === null
            ? null
            : v > 20
              ? t("en charge")
              : v < -20
                ? t("en décharge")
                : t("au repos")
          : v === null
            ? null
            : v < 0
              ? t("injecte")
              : t("soutire")
  return {
    value: v === null ? "–" : watts(flow === "battery" ? Math.abs(v) : v),
    sub,
    color:
      flow === "solar"
        ? "text-warning"
        : flow === "battery"
          ? "text-success"
          : flow === "grid"
            ? "text-cool"
            : "text-primary",
  }
}

/** One energy flow, with its curve of the day at the bottom. */
function EnergyBlock({ flow }: { flow: EnergyFlow }) {
  const { live, today } = useOverview()
  const { value, sub, color } = figure(flow, live, today)
  const points = (today?.points ?? [])
    .map((p): [number, number | null] => [p.ts, p[flow]])
    .filter((p): p is [number, number] => p[1] !== null)
  return (
    <Card className="h-full rounded-3xl">
      <CardContent className="flex h-full flex-col gap-1">
        <div className="grid gap-1">
          <span
            className={cn(
              "text-sm",
              flow === "home" || flow === "grid"
                ? "text-muted-foreground"
                : color
            )}
          >
            {FLOW_LABEL[flow]}
          </span>
          <span className="tabular font-heading text-3xl font-bold">
            {value}
          </span>
          {sub && <span className="text-sm text-muted-foreground">{sub}</span>}
        </div>
        {points.length > 1 && (
          <Sparkline
            points={points}
            format={(v) => watts(v)}
            at={time}
            className={cn("mt-auto h-14 pt-2", color)}
            label={t("Aujourd'hui")}
          />
        )}
      </CardContent>
    </Card>
  )
}

/** Several energy flows in one block, side by side. */
function EnergyFiguresBlock({ flows: chosen }: { flows: EnergyFlow[] }) {
  const { live, today } = useOverview()
  // A flow the home has no measure of (no battery yet) is left out.
  const measured = measuredFlows(live?.roles)
  const flows = chosen.filter((f) => measured.includes(f))
  return (
    <Card className="h-full rounded-3xl">
      <CardContent className="grid h-full grid-cols-2 gap-x-4 gap-y-3">
        {flows.map((flow) => {
          const { value, sub, color } = figure(flow, live, today)
          return (
            <div key={flow} className="grid content-start gap-0.5">
              <span
                className={cn(
                  "text-xs",
                  flow === "home" || flow === "grid"
                    ? "text-muted-foreground"
                    : color
                )}
              >
                {FLOW_LABEL[flow]}
              </span>
              <span className="tabular font-heading text-xl font-bold">
                {value}
              </span>
              {sub && (
                <span className="truncate text-xs text-muted-foreground">
                  {sub}
                </span>
              )}
            </div>
          )
        })}
      </CardContent>
    </Card>
  )
}

function SurplusBlock() {
  const { surplus } = useOverview()
  const exported = surplus?.export ?? null
  const doing = (surplus?.loads ?? [])
    .map((l) => l.status?.text)
    .filter(Boolean)
    .join(", ")
  return (
    <Card className="h-full rounded-3xl">
      <CardContent className="flex flex-wrap items-center gap-3">
        <Sun className="size-5 text-warning" aria-hidden />
        <span className="font-medium">
          {exported !== null && exported > 0
            ? t("Surplus solaire de {kw}", { kw: watts(exported) })
            : t("Pas de surplus solaire")}
        </span>
        {doing && (
          <span className="min-w-0 flex-1 truncate text-sm text-muted-foreground">
            {doing}
          </span>
        )}
        <Link
          to="/energie"
          className="ml-auto inline-flex items-center gap-1 text-sm font-medium hover:underline"
        >
          {t("Voir l'énergie")} <ChevronRight className="size-4" aria-hidden />
        </Link>
      </CardContent>
    </Card>
  )
}

/** The price of electricity now, the next hours, and the Tempo days. */
function PriceBlock() {
  const price = usePrice()
  const tariff = useTariff()
  if (!price.data?.now) return null
  return (
    <PriceNow
      price={price.data}
      tariff={tariff.data?.versions.at(-1)?.tariff}
      className="h-full"
    />
  )
}

/** One light, or the lights of a room together, with their brightness, whites and colours. */
function LightPanelBlock({ config }: { config: Record<string, unknown> }) {
  const { devices, rooms } = useOverview()
  const isLight = (d: DeviceView) => d.traits.includes(TRAIT.light)
  const room =
    typeof config.room_id === "number"
      ? rooms.find((r) => r.id === config.room_id)
      : undefined
  const lights = room
    ? devices.filter((d) => isLight(d) && d.room_id === room.id)
    : devices.filter((d) => isLight(d) && d.id === config.device_id)
  if (lights.length === 0)
    return (
      <Card className="h-full rounded-3xl">
        <CardContent className="text-sm text-muted-foreground">
          {t("Lumière indisponible")}
        </CardContent>
      </Card>
    )
  const one = lights[0]
  const subtitle = room
    ? t("{n} lumière(s)", { n: lights.length })
    : [
        rooms.find((r) => r.id === one.room_id)?.name,
        LIGHT_BRAND[one.source] ?? one.source,
      ]
        .filter(Boolean)
        .join(" · ")
  return (
    <LightPanel
      lights={lights}
      title={room ? room.name : one.name}
      subtitle={subtitle}
      temperature={config.temperature !== false}
      colors={config.colors !== false}
      compact
      className="h-full"
    />
  )
}

function PriceCompactBlock() {
  const price = usePrice()
  if (!price.data?.now) return null
  return <PriceCompact price={price.data} className="h-full" />
}

function ScenesBlock({ ids }: { ids?: number[] }) {
  const { routines, installation } = useOverview()
  const run = useMutation({
    mutationFn: (r: Routine) => api.runRoutine(r.id),
    onSuccess: (res, r) => {
      const failed = res.results.filter((x) => !x.ok).length
      if (failed)
        toast.warning(
          t("« {name} » : {failed} action(s) en échec", {
            name: r.name,
            failed,
          })
        )
      else toast.success(t("« {name} » exécutée", { name: r.name }))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const list = routines.filter((r) =>
    ids && ids.length > 0
      ? ids.includes(r.id)
      : r.actions.some(
          (a) =>
            isDeviceAction(a) ||
            isComfortAction(a) ||
            a.installation_id === installation?.id
        )
  )
  return (
    <Card className="h-full rounded-3xl">
      <CardContent className="grid gap-3">
        <Title>{t("Scènes")}</Title>
        {list.length === 0 ? (
          <p className="text-sm text-muted-foreground">{t("Aucune scène.")}</p>
        ) : (
          <div className="flex flex-wrap gap-2">
            {list.map((r) => (
              <Button
                key={r.id}
                variant="outline"
                size="sm"
                disabled={run.isPending}
                onClick={() => run.mutate(r)}
              >
                <Play /> {r.name}
              </Button>
            ))}
          </div>
        )}
      </CardContent>
    </Card>
  )
}

/** The zone of the installation a device is (a block of a zone's history or air). */
function useZone(id: number) {
  const { devices, installation } = useOverview()
  const d = devices.find((x) => x.id === id)
  const ref = d ? zoneOf(d) : undefined
  return ref
    ? installation?.zones.find(
        (z) => z.system_id === ref.system_id && z.zone_id === ref.zone_id
      )
    : undefined
}

function ZoneHistoryBlock({ id }: { id: number }) {
  const zone = useZone(id)
  return zone ? <ZoneHistory zone={zone} /> : <Missing />
}

function AirQualityBlock({ id }: { id: number }) {
  const zone = useZone(id)
  return zone ? <AirQualityCard zone={zone} /> : <Missing />
}

function Missing() {
  return <Placeholder label={t("Appareil indisponible")} />
}

/** A charger (the one chosen, else the first): its card of the charging page, or its curve. */
function ChargerBlock({ id, curve }: { id?: number; curve: boolean }) {
  const { devices } = useOverview()
  const chargers = devices.filter((d) => d.traits.includes(TRAIT.evCharger))
  const d = chargers.find((x) => x.id === id) ?? chargers[0]
  // When the devices were last read: the end of a charge is counted from it.
  const readAt =
    useQuery({ queryKey: ["devices"], queryFn: api.devices }).dataUpdatedAt /
    1000
  if (!d) return <Missing />
  return curve ? (
    <PowerCurve device={d} />
  ) : (
    <ChargerCard device={d} readAt={readAt} />
  )
}

function SolarPanelsBlock() {
  const { devices } = useOverview()
  const now = new Date()
  const day = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, "0")}-${String(now.getDate()).padStart(2, "0")}`
  return <SolarPanels devices={devices} today={day} withCurve />
}

function VentilationBlock() {
  const { devices } = useOverview()
  const unit = devices.find(isUnit)
  if (!unit) return <Missing />
  const rooms = devices.filter(
    (d) => isRoom(d) && d.source_id === unit.source_id
  )
  return <House unit={unit} rooms={rooms} canDrive={unit.can_control} />
}

/** The scenes of the lights: all of them, or (`wide`, the lights page) those over several rooms. */
function LightScenesBlock({
  wide,
  editing,
}: {
  wide: boolean
  editing: boolean
}) {
  const { devices } = useOverview()
  const scenes = useQuery({
    queryKey: ["scenes"],
    queryFn: api.scenes,
    staleTime: 60_000,
  })
  const all = scenes.data ?? []
  const list = wide
    ? wideScenes(
        all,
        devices.filter((d) => d.traits.includes(TRAIT.light))
      )
    : all
  if (list.length === 0)
    return wide && !editing ? null : (
      <Placeholder
        label={
          wide ? t("Aucune scène sur plusieurs pièces.") : t("Aucune scène.")
        }
      />
    )
  return (
    <LightScenes scenes={list} canDrive={currentUser()?.role === "admin"} />
  )
}

/** What Enedis measured (Linky) day by day, what it cost, and how much the modules measure of it. */
function LinkyBlock({ own }: { own?: number }) {
  const installation = useOverview().installation?.id ?? null
  // On the energy page it follows the period chosen there, unless set otherwise; Linky has no
  // today, so the day shows its last week.
  const page = useContext(EnergyPeriodContext)?.period
  const days = own ?? (page ? (page === "day" ? 7 : PERIOD_DAYS[page]) : 30)
  // Once the installation chosen is known: not asked a first time without it.
  const known = useQuery({
    queryKey: ["status"],
    queryFn: api.status,
  }).isSuccess
  const data = useQuery({
    queryKey: ["linky", days, installation],
    queryFn: () => api.linky(days, installation),
    enabled: known,
    staleTime: 30 * 60_000,
  })
  const list = data.data?.days ?? []
  const used = list.filter((d) => d.consumption !== null)
  if (used.length === 0)
    return <Placeholder label={t("Pas encore de relevé Linky.")} />
  const total = used.reduce((n, d) => n + (d.consumption ?? 0), 0)
  const costs = used.filter((d) => d.cost !== null)
  const cost = costs.reduce((n, d) => n + (d.cost ?? 0), 0)
  const estimated = costs.some((d) => d.estimated)
  // Beyond a quarter, a bar a month: hundreds of thin days say nothing.
  const monthly = days > 90
  const bars = monthly
    ? [
        ...used
          .reduce((m, d) => {
            const k = d.day.slice(0, 7)
            m.set(k, (m.get(k) ?? 0) + (d.consumption ?? 0))
            return m
          }, new Map<string, number>())
          .entries(),
      ].map(([day, consumption]) => ({ day, consumption }))
    : used.map((d) => ({ day: d.day, consumption: d.consumption ?? 0 }))
  const max = Math.max(...bars.map((d) => d.consumption), 0.001)
  // What the modules measured of what the meter counted, over the days both know.
  const both = used.filter((d) => d.measured !== null)
  const share =
    both.length > 0
      ? both.reduce((n, d) => n + (d.measured ?? 0), 0) /
        Math.max(
          both.reduce((n, d) => n + (d.consumption ?? 0), 0),
          0.001
        )
      : null
  return (
    <Card className="h-full rounded-3xl">
      <CardContent className="grid h-full gap-3">
        <Title meta={t("{n} jours", { n: used.length })}>
          {t("Linky · Enedis")}
        </Title>
        <div className="flex flex-wrap items-baseline gap-x-4 gap-y-1">
          <span className="tabular font-heading text-2xl font-semibold">
            {kwh(total)}
          </span>
          {costs.length > 0 && (
            <span className="tabular text-muted-foreground">
              {estimated ? "≈ " : ""}
              {cost.toLocaleString(undefined, {
                style: "currency",
                currency: "EUR",
              })}
            </span>
          )}
        </div>
        <div
          className="flex h-20 items-end gap-px"
          aria-label={
            monthly
              ? t("Consommation mois par mois")
              : t("Consommation jour par jour")
          }
        >
          {bars.map((d) => (
            <div
              key={d.day}
              title={`${d.day} · ${kwh(d.consumption)}`}
              className="min-w-0 flex-1 rounded-t-sm bg-cool/70"
              style={{ height: `${(d.consumption / max) * 100}%` }}
            />
          ))}
        </div>
        <p className="text-xs text-muted-foreground">
          {share !== null
            ? t(
                "Relevé par Enedis, le lendemain. Vos modules en mesurent {n} %.",
                { n: Math.round(share * 100) }
              )
            : t("Relevé par Enedis, le lendemain.")}
        </p>
      </CardContent>
    </Card>
  )
}

/** A block of the overview; one of a type this version does not know shows nothing. */
/** While editing, a block with nothing to show yet still shows what it is. */
function Placeholder({ label }: { label: string }) {
  return (
    <Card className="h-full rounded-3xl border-dashed">
      <CardContent className="text-sm text-muted-foreground">
        {label}
      </CardContent>
    </Card>
  )
}

function WeatherBlock({ editing }: { editing: boolean }) {
  const { installation } = useOverview()
  const weather = useQuery({
    queryKey: ["weather", installation?.id],
    queryFn: () => api.weather(installation?.id),
    refetchInterval: 10 * 60_000,
  })
  if (weather.data?.weather) return <WeatherCard className="h-full" />
  return editing ? (
    <Placeholder label={t("Météo (pas encore de données)")} />
  ) : null
}

export function BlockView({
  block,
  editing = false,
}: {
  block: DashboardBlock
  editing?: boolean
}) {
  const c = block.config
  switch (block.type) {
    case "energy":
      return Array.isArray(c.flows) ? (
        <EnergyFiguresBlock flows={c.flows as EnergyFlow[]} />
      ) : (
        <EnergyBlock flow={(c.flow as EnergyFlow) ?? "solar"} />
      )
    case "surplus":
      return <SurplusBlock />
    case "group":
      return <GroupBlock config={c as GroupConfig} />
    case "device":
      return (
        <DeviceBlock
          id={Number(c.device_id)}
          curve={typeof c.curve === "string" ? c.curve : undefined}
        />
      )
    case "chart":
      return (
        <ChartBlock
          id={Number(c.device_id)}
          fields={chartSeries(c)}
          hours={Number(c.hours ?? 24)}
          view={c.view === "comfort" ? "comfort" : "curves"}
          tall={c.tall === true}
        />
      )
    case "internet":
      return <InternetBlock hours={Number(c.hours ?? 24)} />
    case "weather":
      return <WeatherBlock editing={editing} />
    case "scenes":
      return <ScenesBlock ids={c.routine_ids as number[] | undefined} />
    case "price":
      return <PriceBlock />
    case "price_now":
      return <PriceCompactBlock />
    case "energy_kpis":
      return <EnergyKpisBlock config={c} />
    case "energy_flow":
      return <EnergyFlowBlock />
    case "energy_curve":
      return <EnergyCurveBlock config={c} />
    case "energy_lines":
      return <EnergyLinesBlock config={c} />
    case "energy_bars":
      return <EnergyBarsBlock config={c} />
    case "energy_breakdown":
      return <EnergyBreakdownBlock config={c} />
    case "energy_measures":
      return <EnergyMeasuresBlock config={c} />
    case "energy_surplus":
      return <EnergySurplusBlock />
    case "energy_shedding":
      return <SheddingBlock />
    case "zone_history":
      return <ZoneHistoryBlock id={Number(c.device_id)} />
    case "air_quality":
      return <AirQualityBlock id={Number(c.device_id)} />
    case "light_scenes":
      return <LightScenesBlock wide={c.wide === true} editing={editing} />
    case "light_room":
      return (
        <LightRoomBlock
          room={typeof c.room_id === "number" ? c.room_id : null}
        />
      )
    case "plug_summary":
      return <PlugSummaryBlock />
    case "plug_room":
      return (
        <PlugRoomBlock
          room={typeof c.room_id === "number" ? c.room_id : null}
        />
      )
    case "plug_buttons":
      return <PlugButtonsBlock />
    case "plug_remotes":
      return <PlugRemotesBlock />
    case "plug_tvs":
      return <PlugTvsBlock />
    case "plug_vacuums":
      return <PlugVacuumsBlock />
    case "plug_fans":
      return <PlugFansBlock />
    case "favorites":
      return <FavoritesBlock />
    case "shutter_room":
      return (
        <ShutterRoomBlock
          room={typeof c.room_id === "number" ? c.room_id : null}
        />
      )
    case "ventilation_valves":
      return <VentilationValvesBlock />
    case "solar_kpis":
      return <SolarKpisBlock />
    case "climate_zones":
      return (
        <ClimateZonesBlock
          group={typeof c.group === "string" ? c.group : null}
        />
      )
    case "climate_heaters":
      return <HeatersBlock />
    case "climate_devices":
      return typeof c.source === "string" ? (
        <ClimateDevicesBlock source={c.source} />
      ) : null
    case "light_panel":
      return <LightPanelBlock config={c} />
    case "charger":
    case "charger_curve":
      return (
        <ChargerBlock
          id={typeof c.device_id === "number" ? c.device_id : undefined}
          curve={block.type === "charger_curve"}
        />
      )
    case "solar_today":
      return <TodayCurve />
    case "solar_days":
      return <DaysCard />
    case "solar_panels":
      return <SolarPanelsBlock />
    case "solar_forecast":
      return <ForecastCard />
    case "ventilation_house":
      return <VentilationBlock />
    case "ventilation_rooms":
      return (
        <VentilationRoomsChart
          field={typeof c.field === "string" ? c.field : "humidity"}
          hours={Number(c.hours ?? 24)}
          tall={c.tall === true}
        />
      )
    // An empty cell, to leave room: seen only while arranging.
    case "linky":
      return <LinkyBlock own={c.days != null ? Number(c.days) : undefined} />
    case "spacer":
      return editing ? (
        <Placeholder label={t("Espace vide")} />
      ) : (
        <div aria-hidden className="h-full" />
      )
    default:
      return null
  }
}
