import { useEffect, useMemo } from "react"
import { useQuery } from "@tanstack/react-query"
import { api, type DeviceView } from "@/lib/api"
import type { HomePlan, PlanRoom, Point } from "@/lib/home-plan"
import { area, indoor, inside, levelOf, newBuilding } from "@/lib/home-plan"
import { openDraft, useDraft } from "@/lib/plan-draft"
import { TRAIT } from "@/lib/traits.generated"
import { t } from "@/lib/i18n"
import {
  ofThisServer,
  useAllRooms,
  useChosenInstallation,
} from "@/lib/selected-installation"
import { deviceType } from "@/lib/device-icons"
import type { Choice } from "./parts"
import { skyKind, type SkyState } from "./sky"

export const PLAN_KEY = ["home-plan"]

export const useHomePlan = () =>
  useQuery({ queryKey: PLAN_KEY, queryFn: api.homePlan })

const firstPlan = (): HomePlan => ({
  version: 1,
  site: { w: 24, d: 18, north: 0, items: [] },
  buildings: [
    newBuilding(
      t("Maison"),
      { level: t("Rez-de-chaussée"), room: t("Pièce") },
      [12, 9],
      10,
      8
    ),
  ],
  devices: [],
})

/** The plan being changed, opened from the one of the server. */
export function useOpenDraft() {
  const view = useHomePlan()
  const draft = useDraft()
  const data = view.data
  useEffect(() => {
    if (data?.can_edit && !data.unreadable) openDraft(data, firstPlan)
  }, [data])
  // The browser asks before the page is closed or loaded again.
  const dirty = !!draft && draft.plan !== draft.start
  useEffect(() => {
    if (!dirty) return
    const ask = (e: BeforeUnloadEvent) => e.preventDefault()
    addEventListener("beforeunload", ask)
    return () => removeEventListener("beforeunload", ask)
  }, [dirty])
  return { view, draft, dirty }
}

const NO_DEVICE: DeviceView[] = []
/** Neither a thing nor a place: a deck on the screen, its pads, a group of lights, a radio. */
const NO_OBJECT = /^(audio\.|button|light\.show|zigbee\.)/

/** The devices the plan may hold: those of this server, but what has no place in a home. */
export function useOwnDevices() {
  const devices = useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    refetchInterval: 10_000,
  })
  const all = useQuery({
    queryKey: ["status"],
    queryFn: api.status,
    staleTime: 60_000,
  }).data
  const list = useMemo(
    () =>
      (devices.data ?? NO_DEVICE).filter(
        (d) =>
          ofThisServer(d, all ?? []) &&
          deviceType(d).id !== "remote" &&
          !NO_OBJECT.test(d.kind) &&
          !d.traits.includes(TRAIT.solarPanel)
      ),
    [devices.data, all]
  )
  return { list, loading: devices.isLoading }
}

/** The name of a room of the plan: the one it has in Breezone now, when it is linked. */
export function useRoomName() {
  const rooms = useAllRooms().data
  return (r: PlanRoom) => rooms?.find((x) => x.id === r.room_id)?.name ?? r.name
}

function useHomeWeather() {
  const chosen = useChosenInstallation()
  return useQuery({
    queryKey: ["weather", chosen?.id ?? null],
    queryFn: () => api.weather(chosen?.id),
    refetchInterval: 10 * 60_000,
  })
}

/** The weather to draw on the home, and in words; the same object while it does not change. */
export function useSky() {
  const { data } = useHomeWeather()
  const report = data?.weather
  const { azimuth, elevation } = data?.sun ?? {}
  const kind = skyKind(report?.code ?? null)
  const sky = useMemo<SkyState | null>(
    () =>
      azimuth === undefined || elevation === undefined
        ? null
        : { kind, sun: { azimuth, elevation } },
    [kind, azimuth, elevation]
  )
  return { sky, report: report ?? null }
}

/** The sun is down, where the home is. */
export function useIsNight() {
  const { data, dataUpdatedAt } = useHomeWeather()
  const sun = data?.sun
  if (!sun?.sunrise || !sun.sunset) return false
  const now = dataUpdatedAt / 1000
  return now < sun.sunrise || now > sun.sunset
}

/** The whole building, then its floors from the highest to the lowest; none for a single floor. */
export function floorsOf(plan: HomePlan, buildingId: string): Choice<string>[] {
  const b = plan.buildings.find((x) => x.id === buildingId)
  if (!b || b.levels.length < 2) return []
  return [
    { id: b.id, label: t("Tous les étages") },
    ...b.levels.map((l) => ({ id: l.id, label: l.name })).reverse(),
  ]
}

const AROUND: Point[] = [
  [0, 0.25],
  [0, -0.25],
  [0.25, 0],
  [-0.25, 0],
]

/** The room a device is drawn in. */
export function placeOf(plan: HomePlan, level: string | undefined, p: Point) {
  const found = levelOf(plan, level)
  const rooms = found?.level.rooms ?? []
  const indoors = (at: Point) => rooms.find((r) => !r.out && inside(r.poly, at))
  const room =
    indoors(p) ??
    // On a wall, as a shutter is: the room beside it.
    AROUND.map(([x, y]) => indoors([p[0] + x, p[1] + y])).find(Boolean) ??
    rooms.find((r) => inside(r.poly, p))
  return found ? { ...found, room: room ?? null } : null
}

/** The largest room of a floor, where what is added first goes. */
export const mainRoom = (plan: HomePlan, level: string) => {
  const l = levelOf(plan, level)?.level
  return l
    ? ([...indoor(l)].sort((a, b) => area(b.poly) - area(a.poly))[0] ?? null)
    : null
}
