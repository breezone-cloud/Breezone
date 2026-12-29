import {
  BatteryMedium,
  Car,
  House,
  Sun,
  UtilityPole,
  type LucideIcon,
} from "lucide-react"
import { watts } from "@/lib/format"
import type { FlowId, HomeEnergy } from "@/lib/home-energy"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { ENERGY_TINT } from "./energy-lines"
import { Tag, TAG } from "./home-view"
import { PanelTitle } from "./parts"
import type { HomeScene } from "./scene"

type Line = { id: FlowId | "home"; icon: LucideIcon; name: string }

const IDLE = 5

/** What is measured now, in words. */
export function energyLines({ power, soc, plugged }: HomeEnergy): Line[] {
  const { battery = 0, grid = 0, car = 0 } = power
  const full = soc !== null && ` ${Math.round(soc)} %`
  const all: Line[] = [
    { id: "solar", icon: Sun, name: t("Solaire") },
    {
      id: "grid",
      icon: UtilityPole,
      name: grid < 0 ? t("Vers le réseau") : t("Du réseau"),
    },
    {
      id: "battery",
      icon: BatteryMedium,
      name: [
        `${t("Batterie")}${full || ""}`,
        Math.abs(battery) >= IDLE &&
          (battery > 0 ? t("en charge") : t("restitue")),
      ]
        .filter(Boolean)
        .join(", "),
    },
    {
      id: "car",
      icon: Car,
      name:
        car < IDLE && plugged
          ? `${t("Voiture")}, ${t("branchée")}`
          : t("Voiture"),
    },
    { id: "home", icon: House, name: t("Maison") },
  ]
  return all.filter((l) => power[l.id] !== undefined)
}

const figure = (now: HomeEnergy, id: Line["id"]) =>
  watts(Math.abs(now.power[id] ?? 0))

/** The figures over the land. */
export function EnergyTags({
  scene,
  now,
  onHome,
}: {
  scene: HomeScene
  now: HomeEnergy
  onHome: () => void
}) {
  return (
    <>
      <span className="contents">
        <Tag scene={scene} name="energy:meter" className="group size-8">
          <span
            tabIndex={0}
            aria-label={t("Compteur électrique")}
            className="pointer-events-auto absolute inset-0 rounded-full outline-none focus-visible:ring-2 focus-visible:ring-ring"
          />
          <span
            aria-hidden
            className={cn(
              TAG,
              "absolute bottom-full left-1/2 -translate-x-1/2 opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100"
            )}
          >
            {t("Compteur électrique")}
          </span>
        </Tag>
      </span>
      {energyLines(now).map(({ id, icon: Icon, name }) => (
        <Tag
          key={id}
          scene={scene}
          name={`energy:${id}`}
          onClick={id === "home" ? onHome : undefined}
          title={id === "home" ? name : undefined}
          className={cn(TAG, "flex items-center gap-1.5 text-left")}
        >
          <Icon
            className="size-4 shrink-0"
            style={{ color: ENERGY_TINT[id] }}
            aria-hidden
          />
          <span>
            <span className="tabular">{figure(now, id)}</span>
            <small className="hidden font-medium text-white/75 sm:block">
              {name}
            </small>
          </span>
        </Tag>
      ))}
    </>
  )
}

/** The side of the energy: the figures of now, then what uses it. */
export function EnergyPanel({
  now,
  roomName,
}: {
  now: HomeEnergy
  roomName: (id: string) => string | undefined
}) {
  const uses = [
    ...now.uses.map((u) => ({
      ...u,
      place: u.room ? roomName(u.room) : undefined,
    })),
    ...(now.other !== null && now.uses.length
      ? [
          {
            key: "other",
            name: t("Autres usages"),
            place: undefined,
            power: now.other,
          },
        ]
      : []),
  ]
  const top = Math.max(1, ...uses.map((u) => u.power))
  return (
    <>
      <PanelTitle>{t("En ce moment")}</PanelTitle>
      {energyLines(now).map(({ id, icon: Icon, name }) => (
        <div
          key={id}
          className="flex shrink-0 items-center gap-3 rounded-2xl border px-3 py-2"
        >
          <span
            className="grid size-8 shrink-0 place-items-center rounded-xl [&_svg]:size-4"
            style={{
              color: ENERGY_TINT[id],
              background: `color-mix(in oklab, ${ENERGY_TINT[id]} 18%, transparent)`,
            }}
          >
            <Icon aria-hidden />
          </span>
          <span className="min-w-0 flex-1 truncate text-sm font-medium">
            {name}
          </span>
          <span className="tabular text-sm font-semibold">
            {figure(now, id)}
          </span>
        </div>
      ))}
      <PanelTitle>{t("Ce qui consomme")}</PanelTitle>
      {!uses.length && (
        <p className="text-sm text-muted-foreground">
          {t("Aucune consommation n’est mesurée appareil par appareil.")}
        </p>
      )}
      {uses.map((u) => (
        <div key={u.key} className="grid shrink-0 gap-1 px-1">
          <div className="flex items-baseline justify-between gap-3 text-sm">
            <span className="min-w-0 truncate font-medium">
              {u.name}
              {u.place && u.place !== u.name && (
                <span className="font-normal text-muted-foreground">
                  {" "}
                  · {u.place}
                </span>
              )}
            </span>
            <span className="tabular shrink-0 font-semibold">
              {watts(u.power)}
            </span>
          </div>
          <span className="h-1.5 overflow-hidden rounded-full bg-muted">
            <span
              className="block h-full rounded-full bg-heat"
              style={{ width: `${(u.power / top) * 100}%` }}
            />
          </span>
        </div>
      ))}
    </>
  )
}
