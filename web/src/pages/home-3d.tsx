import { useMemo, useState } from "react"
import { useQuery } from "@tanstack/react-query"
import { Link } from "react-router"
import {
  ArrowLeft,
  Bot,
  Box,
  Car,
  ChevronsDownUp,
  ChevronsUpDown,
  LayoutGrid,
  Moon,
  Palette,
  Pencil,
  Power,
  Sun,
  Zap,
} from "lucide-react"
import { api, type DeviceView } from "@/lib/api"
import { CHARGER_STATUS } from "@/lib/charger"
import { deviceType, DeviceTypeIcon, hasTrait } from "@/lib/device-icons"
import { errorText, formatTemp, watts } from "@/lib/format"
import { energyLayout, homeEnergy, type FlowId } from "@/lib/home-energy"
import { levelOf, linkedItems, type HomePlan } from "@/lib/home-plan"
import { t, tn } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { weatherLook, type WeatherReport } from "@/lib/weather"
import { PageHeader } from "@/components/app-shell"
import { ConfirmDialog } from "@/components/confirm"
import {
  DevicePanel,
  DeviceSwitch,
  litOf,
  offable,
  useLights,
} from "@/components/home3d/device-panel"
import { EnergyPanel, EnergyTags } from "@/components/home3d/energy-panel"
import { HomeView, Shown, Tag, TAG } from "@/components/home3d/home-view"
import { CHARGE, isLight, TONE, type LiveLook } from "@/components/home3d/looks"
import {
  ChoiceRow,
  Choices,
  FLOATING,
  Panel,
  PanelTitle,
} from "@/components/home3d/parts"
import { DropFile } from "@/components/home3d/import-dialog"
import { ProposalRow } from "@/components/home3d/proposal-row"
import type { HomeScene } from "@/components/home3d/scene"
import { storedStyle } from "@/components/home3d/styles"
import { useSendScene } from "@/components/home3d/use-send-scene"
import {
  floorsOf,
  placeOf,
  useHomePlan,
  useIsNight,
  useOwnDevices,
  useRoomName,
  useSky,
} from "@/components/home3d/use-home"
import { OverviewContext } from "@/components/overview/context"
import { look } from "@/components/overview/device-look"
import { useHomeData } from "@/components/overview/home-data"
import { Button } from "@/components/ui/button"
import { BrandLoader } from "@/components/brand"

/** The height left under the title of the page. */
export const WORK =
  "grid gap-4 lg:h-[calc(100dvh-11rem)] lg:min-h-[30rem] *:min-h-0"

/** The home in 3D, with what its devices do now. */
export function Home3dPage() {
  const plan = useHomePlan()
  const unreadable = !!plan.data?.unreadable
  const canEdit = !!plan.data?.can_edit && !unreadable
  useSendScene(plan.data)
  if (plan.data?.plan?.buildings.length)
    return <Home3d plan={plan.data.plan} canEdit={canEdit} />
  return (
    <>
      <PageHeader title={t("Maison 3D")} />
      {plan.isPending ? (
        <BrandLoader label={t("Chargement")} className="h-[60dvh]" />
      ) : (
        <div className="grid justify-items-center gap-4 rounded-3xl border border-dashed px-6 py-16 text-center">
          <Box className="size-10 text-muted-foreground" aria-hidden />
          <p className="max-w-md text-sm text-muted-foreground">
            {plan.error
              ? errorText(plan.error)
              : unreadable
                ? t(
                    "Ce plan a été dessiné par une version plus récente de Breezone. Mettez Breezone à jour pour le voir."
                  )
                : canEdit
                  ? t(
                      "Dessinez les pièces, puis placez vos modules : la maison montre leur état en direct."
                    )
                  : t("La maison n’a pas encore été dessinée.")}
          </p>
          {canEdit && (
            <>
              <div className="w-full max-w-xl text-left">
                <ProposalRow />
              </div>
              <div className="flex flex-wrap justify-center gap-2">
                <Button asChild>
                  <Link to="/maison-3d/modifier/pieces">
                    <Pencil /> {t("Dessiner la maison")}
                  </Link>
                </Button>
                <Button asChild variant="outline">
                  <Link to="/maison-3d/assistant">
                    <Bot /> {t("Claude ou ChatGPT")}
                  </Link>
                </Button>
              </div>
              <DropFile className="w-full max-w-xl" />
            </>
          )}
        </div>
      )}
    </>
  )
}

const temperatureOf = (devices: DeviceView[]) => {
  const all = devices.flatMap((d) => {
    const s = (d.available ? (d.state ?? {}) : {}) as Record<string, unknown>
    const v = s.room_temp ?? s.temperature
    return typeof v === "number" &&
      ["climate", "sensor"].includes(deviceType(d).id)
      ? [v]
      : []
  })
  return all.length ? all.reduce((a, b) => a + b, 0) / all.length : null
}

const WEATHER = "home3d-weather"

/** Whether this browser shows the weather on the home; it does unless told. */
function shownWeather() {
  try {
    return localStorage.getItem(WEATHER) !== "off"
  } catch {
    return true
  }
}

function keepWeather(on: boolean) {
  try {
    localStorage.setItem(WEATHER, on ? "on" : "off")
  } catch {
    // Private browsing: the choice lasts for the page.
  }
}

function SkyChip({ report }: { report: WeatherReport }) {
  const { icon: Icon, label } = weatherLook(report.code)
  return (
    <span
      className={cn(
        FLOATING,
        "flex items-center gap-2 rounded-xl px-3 py-1.5 text-sm"
      )}
    >
      <Icon className="size-4 text-primary" aria-hidden />
      {report.temperature !== null && (
        <b className="tabular font-semibold">
          {formatTemp(report.temperature, 0)}
        </b>
      )}
      {label}
    </span>
  )
}

type Chosen =
  { kind: "room"; id: string } | { kind: "device"; id: number } | null

function Home3d({ plan, canEdit }: { plan: HomePlan; canEdit: boolean }) {
  const home = useHomeData()
  const { list: devices } = useOwnDevices()
  const roomName = useRoomName()
  const lights = useLights()
  const dark = useIsNight()
  const [asked, setAsked] = useState<boolean | null>(null)
  const night = asked ?? dark
  const first = plan.buildings[0]
  const [wanted, setView] = useState(first.levels[first.ground].id)
  const [together, setTogether] = useState(false)
  const [openings, setOpenings] = useState(true)
  const [roofs, setRoofs] = useState(true)
  const [chosen, setChosen] = useState<Chosen>(null)
  const [mode, setMode] = useState<"devices" | "energy">("devices")
  const [weather, setWeather] = useState(shownWeather)
  const { sky, report } = useSky()
  const live = useQuery({
    queryKey: ["energy-live"],
    queryFn: api.energyLive,
    refetchInterval: mode === "energy" ? 5_000 : 60_000,
  }).data
  // Those that make or measure energy, even without a place in the home.
  const everyDevice = useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
  }).data
  const now = useMemo(
    () => homeEnergy(plan, live, everyDevice ?? devices),
    [plan, live, everyDevice, devices]
  )
  const powered = mode === "energy" && !!now
  const flows = (["solar", "grid", "battery", "car"] as FlowId[])
    .filter((f) => now?.power[f] !== undefined)
    .join(" ")
  const chargers = devices
    .filter((d) => hasTrait(d, "ev.charger"))
    .map((d) => d.id)
    .join(" ")
  const layout = useMemo(
    () => {
      const shown = new Set(flows.split(" ") as FlowId[])
      return powered ? energyLayout(plan, devices, shown) : null
    },
    // Of the devices, only which are chargers matters: the lines stay while the figures change.
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [plan, powered, flows, chargers]
  )
  const energy = useMemo(
    () => (powered && now ? { now, layout } : null),
    [powered, now, layout]
  )
  const [asking, setAsking] = useState(false)

  // The plan may have changed since: a floor that is gone shows the land.
  const building =
    plan.buildings.find((b) => b.id === wanted) ??
    levelOf(plan, wanted)?.building
  const view = building ? wanted : "site"
  const floors = building ? floorsOf(plan, building.id) : []

  /** The furniture that shows a device. */
  const linked = useMemo(
    () =>
      linkedItems(plan).flatMap(({ item, level }) => {
        const d = devices.find((x) => x.id === item.device_id)
        const at = placeOf(plan, level, [item.x, item.y])
        return d ? [{ item, p: { level }, d, at }] : []
      }),
    [plan, devices]
  )
  const placed = useMemo(() => {
    const own = plan.devices.flatMap((p) => {
      const d = devices.find((x) => x.id === p.device_id)
      return d
        ? [{ p: { level: p.level }, d, at: placeOf(plan, p.level, [p.x, p.y]) }]
        : []
    })
    // Those without a place of their own are where the furniture is.
    const seen = new Set(own.map((x) => x.d.id))
    for (const { p, d, at } of linked)
      if (!seen.has(d.id)) {
        seen.add(d.id)
        own.push({ p, d, at })
      }
    return own
  }, [plan, devices, linked])
  const where = (x: (typeof placed)[number]) =>
    [
      plan.buildings.length > 1 &&
        x.at?.building.id !== first.id &&
        x.at?.building.name,
      x.at?.room ? roomName(x.at.room) : !x.at && t("Terrain"),
    ]
      .filter(Boolean)
      .join(", ")

  const inRoom = (id: string) => {
    const room = plan.buildings
      .flatMap((b) => b.levels.flatMap((l) => l.rooms))
      .find((r) => r.id === id)
    if (!room) return null
    const list = devices.filter((d) => {
      const x = placed.find((y) => y.d.id === d.id)
      return x
        ? x.at?.room?.id === id
        : room.room_id !== undefined && d.room_id === room.room_id
    })
    return { room, list }
  }

  const showDevice = (id: number) => {
    const x = placed.find((y) => y.d.id === id)
    if (x && view !== "site" && view !== x.at?.building.id)
      setView(x.p.level ?? "site")
    setChosen({ kind: "device", id })
  }

  const labels = (scene: HomeScene, live: ReadonlyMap<number, LiveLook>) => {
    const stands = new Set(plan.devices.map((p) => p.device_id))
    const pin = (x: (typeof placed)[number]) => {
      const s = live.get(x.d.id)
      const on = chosen?.kind === "device" && chosen.id === x.d.id
      const tint = s?.alert
        ? "var(--destructive)"
        : s?.on && s.family === "climate"
          ? TONE[s.mode]
          : s?.on
            ? "var(--primary)"
            : undefined
      return (
        <Tag
          key={x.d.id}
          scene={scene}
          name={`device:${x.d.id}`}
          title={x.d.name}
          onClick={() => showDevice(x.d.id)}
          className={cn(
            TAG,
            "grid size-6 place-items-center rounded-full p-0 text-white/75 sm:size-8",
            on && "bg-primary"
          )}
        >
          <DeviceTypeIcon
            of={deviceType(x.d)}
            className="size-3.5 sm:size-4"
            style={{ color: on ? "var(--primary-foreground)" : tint }}
            aria-hidden
          />
        </Tag>
      )
    }
    const showsPin = (d: DeviceView) =>
      !isLight(d) || (chosen?.kind === "device" && chosen.id === d.id)
    const own = (x: (typeof placed)[number]) =>
      stands.has(x.d.id) && showsPin(x.d)
    /** Over a car, what its charger does; over the rest, the device. */
    const over = ({ item, d }: (typeof linked)[number]) => {
      const s = live.get(d.id)
      const on = chosen?.kind === "device" && chosen.id === d.id
      const car = item.kind === "car" && s?.charge !== undefined
      const power = (d.state as { power?: unknown } | null)?.power
      const text = [
        CHARGER_STATUS[s?.charge ?? ""],
        typeof power === "number" && power > 0 && watts(power),
      ]
        .filter(Boolean)
        .join(" · ")
      const tint = s?.alert
        ? "var(--destructive)"
        : s?.charge
          ? CHARGE[s.charge]
          : s?.on
            ? s.family === "climate"
              ? TONE[s.mode]
              : "var(--primary)"
            : undefined
      const style = { color: on ? "var(--primary-foreground)" : tint }
      return (
        <Tag
          key={item.id}
          scene={scene}
          name={`item:${item.id}`}
          title={d.name}
          onClick={() => showDevice(d.id)}
          className={cn(
            TAG,
            car
              ? "flex items-center gap-1.5"
              : "grid size-6 place-items-center rounded-full p-0 text-white/75 sm:size-8",
            on && "bg-primary text-primary-foreground"
          )}
        >
          {car ? (
            <>
              <Car className="size-4" style={style} aria-hidden />
              {text}
            </>
          ) : (
            <DeviceTypeIcon
              of={deviceType(d)}
              className="size-3.5 sm:size-4"
              style={style}
              aria-hidden
            />
          )}
        </Tag>
      )
    }
    const overs = (shown: (x: (typeof linked)[number]) => boolean) =>
      linked.filter((x) => shown(x) && showsPin(x.d)).map(over)
    if (energy && view === "site")
      return (
        <EnergyTags
          scene={scene}
          now={energy.now}
          onHome={() => {
            const b =
              plan.buildings.find((x) => x.id === layout?.building) ?? first
            setView(b.levels[b.ground].id)
          }}
        />
      )
    if (view === "site")
      return (
        <>
          {plan.buildings.map((b) => {
            const lit = litOf(
              placed.filter((x) => x.at?.building.id === b.id).map((x) => x.d)
            ).length
            return (
              <Tag
                key={b.id}
                scene={scene}
                name={`building:${b.id}`}
                onClick={() => setView(b.levels[b.ground].id)}
                className={TAG}
              >
                {b.name}
                {lit > 0 && (
                  <small className="block font-medium text-white/75">
                    {tn(lit, "{n} lumière", "{n} lumières")}
                  </small>
                )}
              </Tag>
            )
          })}
          {placed.filter((x) => !x.at && own(x)).map(pin)}
          {overs((x) => !x.at)}
        </>
      )
    const level = levelOf(plan, view)?.level
    if (energy)
      return (level ? [level] : (building?.levels ?? [])).flatMap((l) =>
        l.rooms.map((r) => {
          const power = energy.now.rooms.get(r.id)
          if (!level && !power) return null
          return (
            <Tag
              key={r.id}
              scene={scene}
              name={`room:${r.id}`}
              onClick={() => setChosen({ kind: "room", id: r.id })}
              className={TAG}
            >
              {roomName(r)}
              {power !== undefined && (
                <small className="tabular block font-medium text-white/75">
                  {watts(power)}
                </small>
              )}
            </Tag>
          )
        })
      )
    if (!level)
      return (
        <>
          {placed.filter((x) => x.at?.building.id === view && own(x)).map(pin)}
          {overs((x) => x.at?.building.id === view)}
        </>
      )
    return (
      <>
        {level.rooms.map((r) => {
          const list = inRoom(r.id)?.list ?? []
          const lit = litOf(list).length
          const temp = temperatureOf(list)
          const sub = [
            temp !== null && formatTemp(temp),
            lit > 0 && tn(lit, "{n} lumière", "{n} lumières"),
          ]
            .filter(Boolean)
            .join(" · ")
          return (
            <Tag
              key={r.id}
              scene={scene}
              name={`room:${r.id}`}
              onClick={() => setChosen({ kind: "room", id: r.id })}
              className={cn(
                TAG,
                chosen?.kind === "room" &&
                  chosen.id === r.id &&
                  "border-primary"
              )}
            >
              {roomName(r)}
              {sub && (
                <small className="block font-medium text-white/75">{sub}</small>
              )}
            </Tag>
          )
        })}
        {placed.filter((x) => x.p.level === view && own(x)).map(pin)}
        {overs((x) => x.p.level === view)}
      </>
    )
  }

  const all = placed.map((x) => x.d)
  const line = (d: DeviceView, place?: string) => {
    const words = look(d, home.page.traits)
    const state = [words.text, words.value].filter(Boolean).join(" · ")
    return (
      <ChoiceRow
        key={d.id}
        icon={
          <DeviceTypeIcon
            of={deviceType(d)}
            className={words.tone ?? undefined}
            aria-hidden
          />
        }
        title={d.name}
        detail={[place, state].filter(Boolean).join(" · ")}
        onClick={() => showDevice(d.id)}
        end={<DeviceSwitch d={d} />}
      />
    )
  }

  const back = (title: string, detail?: string) => (
    <div className="flex items-center gap-2">
      <Button
        variant="ghost"
        size="icon"
        aria-label={t("Retour")}
        onClick={() => setChosen(null)}
      >
        <ArrowLeft />
      </Button>
      <div className="min-w-0">
        <h2 className="truncate font-semibold">{title}</h2>
        {detail && (
          <p className="truncate text-xs text-muted-foreground">{detail}</p>
        )}
      </div>
    </div>
  )

  const side = () => {
    if (chosen?.kind === "device") {
      const d = devices.find((x) => x.id === chosen.id)
      const x = placed.find((y) => y.d.id === chosen.id)
      if (d)
        return (
          <>
            {back(d.name, x && where(x))}
            <DevicePanel key={d.id} d={d} />
          </>
        )
    }
    if (chosen?.kind === "room") {
      const found = inRoom(chosen.id)
      if (found) {
        const off = offable(found.list)
        return (
          <>
            {back(roomName(found.room))}
            {off.length > 0 && (
              <Button
                variant="outline"
                disabled={lights.isPending}
                onClick={() => lights.mutate({ lights: off, on: false })}
              >
                <Power /> {t("Éteindre les lumières")}
              </Button>
            )}
            {found.list.map((d) => line(d))}
            {!found.list.length && (
              <p className="text-sm text-muted-foreground">
                {t("Aucun module dans cette pièce.")}
              </p>
            )}
            {found.room.room_id !== undefined && (
              <Button asChild variant="ghost">
                <Link to={`/maison/pieces/${found.room.room_id}`}>
                  {t("Mesures de la pièce")}
                </Link>
              </Button>
            )}
          </>
        )
      }
    }
    if (energy)
      return (
        <EnergyPanel
          now={energy.now}
          roomName={(id) => {
            const r = plan.buildings
              .flatMap((b) => b.levels.flatMap((l) => l.rooms))
              .find((x) => x.id === id)
            return r && roomName(r)
          }}
        />
      )
    const lit = litOf(all)
    const others = placed.filter((x) => !isLight(x.d))
    return (
      <>
        {canEdit && <ProposalRow />}
        <PanelTitle>{t("En ce moment")}</PanelTitle>
        {!placed.length && (
          <p className="text-sm text-muted-foreground">
            {t("Aucun module n’est placé dans la maison.")}
          </p>
        )}
        {placed.length > 0 && (
          <h3 className="text-sm font-medium text-muted-foreground">
            {lit.length
              ? tn(lit.length, "{n} lumière allumée", "{n} lumières allumées")
              : t("Aucune lumière allumée")}
          </h3>
        )}
        {placed
          .filter((x) => lit.includes(x.d))
          .map((x) => line(x.d, where(x)))}
        {others.length > 0 && (
          <h3 className="text-sm font-medium text-muted-foreground">
            {t("Appareils")}
          </h3>
        )}
        {others.map((x) => line(x.d, where(x)))}
      </>
    )
  }

  const off = offable(all)
  return (
    <OverviewContext.Provider value={home.page}>
      <PageHeader
        title={t("Maison 3D")}
        actions={
          <>
            {now && (
              <Choices
                label={t("Ce que montre la maison")}
                value={mode}
                choices={[
                  { id: "devices", label: t("Appareils"), icon: LayoutGrid },
                  { id: "energy", label: t("Énergie"), icon: Zap },
                ]}
                onChange={(m) => {
                  setMode(m)
                  setChosen(null)
                }}
              />
            )}
            {!energy && all.some(isLight) && (
              <Button
                variant="outline"
                disabled={!off.length || lights.isPending}
                onClick={() => setAsking(true)}
              >
                <Power /> {t("Tout éteindre")}
              </Button>
            )}
            <Button asChild variant="outline">
              <Link to="/maison-3d/style">
                <Palette /> {t("Style")}
              </Link>
            </Button>
            {canEdit && (
              <Button asChild variant="outline">
                <Link to="/maison-3d/modifier">
                  <Pencil /> {t("Modifier")}
                </Link>
              </Button>
            )}
          </>
        }
      />
      <div className={cn(WORK, "lg:grid-cols-[minmax(0,1fr)_22rem]")}>
        <HomeView
          plan={plan}
          devices={devices}
          style={storedStyle()}
          view={view}
          night={night}
          together={together}
          openings={openings}
          onOpenings={setOpenings}
          roofs={roofs}
          onRoofs={setRoofs}
          energy={energy}
          sky={weather ? sky : null}
          tools={
            sky && (
              <Shown
                on={weather}
                onChange={(v) => {
                  setWeather(v)
                  keepWeather(v)
                }}
              >
                {t("Météo")}
              </Shown>
            )
          }
          events={{
            onBuilding: (id) => {
              const b = plan.buildings.find((x) => x.id === id)
              if (b) setView(b.levels[b.ground].id)
            },
            onRoom: (id) => setChosen({ kind: "room", id }),
            onDevice: showDevice,
          }}
          labels={labels}
          className="h-[70dvh] lg:h-auto"
        >
          <Choices
            floating
            label={t("Bâtiment")}
            value={building?.id ?? "site"}
            choices={[
              { id: "site", label: t("Terrain") },
              ...plan.buildings.map((b) => ({ id: b.id, label: b.name })),
            ]}
            onChange={(id) => {
              const b = plan.buildings.find((x) => x.id === id)
              setView(b ? b.levels[b.ground].id : "site")
            }}
            className="absolute top-3 left-3 max-w-[calc(100%-1.5rem)] sm:max-w-[55%]"
          />
          <div className="absolute top-14 right-3 flex flex-col items-end gap-2 sm:top-3">
            <Choices
              floating
              label={t("Lumière du jour")}
              value={night ? "night" : "day"}
              choices={[
                { id: "night", label: t("Nuit"), icon: Moon },
                { id: "day", label: t("Jour"), icon: Sun },
              ]}
              onChange={(v) => setAsked(v === "night")}
            />
            {weather && report && <SkyChip report={report} />}
            {building && view === building.id && (
              <Button
                size="sm"
                className={cn(FLOATING, "hover:bg-[oklch(0.25_0.03_262)]")}
                onClick={() => setTogether(!together)}
              >
                {together ? <ChevronsUpDown /> : <ChevronsDownUp />}
                {together
                  ? t("Écarter les étages")
                  : t("Rassembler les étages")}
              </Button>
            )}
          </div>
          {floors.length > 0 && (
            <Choices
              floating
              vertical
              label={t("Étage")}
              value={view}
              choices={floors}
              onChange={setView}
              className="absolute bottom-3 left-3 max-h-[60%]"
            />
          )}
        </HomeView>
        <Panel>{side()}</Panel>
      </div>
      <ConfirmDialog
        open={asking}
        title={t("Éteindre toutes les lumières ?")}
        description={tn(
          off.length,
          "{n} lumière allumée sera éteinte.",
          "{n} lumières allumées seront éteintes."
        )}
        onCancel={() => setAsking(false)}
        onConfirm={() => {
          setAsking(false)
          lights.mutate({ lights: off, on: false })
        }}
      />
    </OverviewContext.Provider>
  )
}
