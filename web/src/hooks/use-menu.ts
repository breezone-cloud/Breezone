import { useQuery } from "@tanstack/react-query"
import {
  Activity,
  Blinds,
  CalendarClock,
  Cctv,
  Fan,
  House,
  Lightbulb,
  PlugZap,
  Power,
  Rotate3d,
  SolarPanel,
  Thermometer,
  Timer,
  Zap,
  type LucideIcon,
} from "lucide-react"
import { api, hasLiveFigure, type MenuItem } from "@/lib/api"
import { boardIcon } from "@/lib/board-icons"
import { givesPage } from "@/lib/device-icons"
import type { HomePlanView } from "@/lib/home-plan"
import { lang, t } from "@/lib/i18n"
import { keptAnswer } from "@/lib/kept-answers"
import { wholeMenu } from "@/lib/menu"
import { onPlugsPage } from "@/lib/plug-kinds"
import {
  useChosenInstallation,
  useGoesWithChosen,
} from "@/lib/selected-installation"
import { uiIcon } from "@/lib/ui-icons"
import { isThermal } from "@/components/overview/model"

type Section = {
  /** How the menu kept by the server names it, the same in the app. */
  id: string
  to: string
  label: string
  icon: LucideIcon
  /** Shown only when the home has it (`page:` a page of `PAGE_TRAITS`). */
  when?: "climate" | "energy" | "plug" | "plan" | `page:${string}`
}

/** An entry of the menu: a section of the application, or a dashboard added to it. */
export type MenuEntry = Omit<Section, "when"> &
  Pick<MenuItem, "hidden" | "board" | "mine">

const HOME: Section[] = [
  { id: "overview", to: "/maison", label: t("Vue d'ensemble"), icon: House },
  {
    id: "home_3d",
    to: "/maison-3d",
    label: t("Maison 3D"),
    icon: Rotate3d,
    when: "plan",
  },
  {
    id: "climate",
    to: "/climatisation",
    label: t("Confort thermique"),
    icon: Thermometer,
    when: "climate",
  },
  {
    id: "energy",
    to: "/energie",
    label: t("Énergie"),
    icon: Zap,
    when: "energy",
  },
  {
    id: "lights",
    to: "/lumieres",
    label: t("Lumières"),
    icon: Lightbulb,
    when: "page:lights",
  },
  {
    id: "shutters",
    to: "/volets",
    label: t("Ouvertures"),
    icon: Blinds,
    when: "page:shutters",
  },
  {
    id: "plugs",
    to: "/prises",
    label: t("Prises et télécommandes"),
    icon: Power,
    when: "plug",
  },
  {
    id: "ventilation",
    to: "/ventilation",
    label: t("Ventilation"),
    icon: Fan,
    when: "page:ventilation",
  },
  {
    id: "cameras",
    to: "/cameras",
    label: t("Caméras"),
    icon: Cctv,
    when: "page:cameras",
  },
  {
    id: "solar",
    to: "/solaire",
    label: t("Solaire"),
    icon: SolarPanel,
    when: "page:solar",
  },
  {
    id: "charging",
    to: "/recharge",
    label: t("Recharge"),
    icon: PlugZap,
    when: "page:charging",
  },
]

const AUTOMATIONS: Section[] = [
  {
    id: "schedules",
    to: "/programmations",
    label: t("Programmations"),
    icon: CalendarClock,
  },
  { id: "routines", to: "/routines", label: t("Routines"), icon: Timer },
  { id: "activity", to: "/activity", label: t("Activité"), icon: Activity },
]

/** The energy page is shown once a measure has a role (Settings › Modules) and something to show:
 * a live figure, or a day measured. */
function useEnergy() {
  const live = useQuery({
    queryKey: ["energy-live"],
    queryFn: api.energyLive,
    staleTime: 60_000,
  }).data
  const range = useQuery({
    queryKey: ["energy-range"],
    queryFn: api.energyRange,
    staleTime: 3_600_000,
  }).data
  return (
    !!live &&
    Object.values(live.roles).some(Boolean) &&
    (hasLiveFigure(live) || !!range?.first_day)
  )
}

/** The pages the devices of the installation chosen give (see [goesWith], `PAGE_TRAITS`), and
 * whether this server's modules go with it. */
function useModules() {
  const goes = useGoesWithChosen()
  const devices = useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    staleTime: 60_000,
  }).data?.filter(goes)
  return {
    ours: goes({ installation_id: null }),
    gives: (page: string) => givesPage(devices, page),
    plug: !!devices?.some(onPlugsPage),
  }
}

/** The sections the installation chosen has, hidden or not. */
function useSections() {
  const energy = useEnergy()
  const modules = useModules()
  const pages = useQuery({
    queryKey: ["ui-pages"],
    queryFn: api.uiPages,
    staleTime: 60_000,
  }).data
  // Confort thermique as soon as an installation has Airzone (its own or through another server),
  // or a module has a device that heats or cools (a pellet stove, an electric heater).
  const airzone = !!useQuery({
    queryKey: ["status"],
    queryFn: api.status,
    staleTime: 60_000,
  }).data?.some((i) => i.airzone && (i.zones.length > 0 || i.rights.admin))
  const heaters = !!useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    staleTime: 60_000,
  }).data?.some(isThermal)
  const climate = airzone || heaters
  // This server's home: with its own installations, once it is drawn or for who may draw it.
  const drawn = useQuery({
    queryKey: ["home-plan"],
    queryFn: api.homePlan,
    staleTime: 60_000,
    placeholderData: () => keptAnswer<HomePlanView>(["home-plan"]),
  }).data
  const plan = modules.ours && !!(drawn?.plan || drawn?.can_edit)
  const shown = ({ when }: Section) =>
    when === undefined ||
    (when === "climate" && climate) ||
    (when === "plan" && plan) ||
    (when === "energy" && modules.ours && energy) ||
    (when.startsWith("page:") && modules.gives(when.slice(5))) ||
    (when === "plug" && modules.plug)
  // The pages of this server's modules (an « Ambiance » page…), with its installations.
  const modulePages: Section[] = modules.ours
    ? (pages ?? []).map((p) => ({
        id: `module:${p.module}/${p.id}`,
        to: `/m/${p.module}/${p.id}`,
        label: p.label[lang()],
        icon: uiIcon(p.icon),
      }))
    : []
  return {
    ours: modules.ours,
    home: [...HOME.filter(shown), ...modulePages],
    // Every section of the application, in its usual order.
    order: [...HOME, ...modulePages, ...AUTOMATIONS].map((s) => s.id),
  }
}

export const menuKey = (installationId: number | undefined) => [
  "menu",
  installationId ?? 0,
]

/**
 * The menu of the installation chosen, as its administrators arranged it. `home` and
 * `automations` are what it shows, `all` what it has, hidden entries included, to arrange it. The
 * user's own dashboards (`mine`) go after the rest of the home.
 */
export function useMenu() {
  const { ours, home, order } = useSections()
  const installation = useChosenInstallation()
  const status = useQuery({
    queryKey: ["status"],
    queryFn: api.status,
    staleTime: 60_000,
  })
  const id = installation?.id
  const kept = useQuery({
    queryKey: menuKey(id),
    queryFn: () => api.menu(id!),
    enabled: id !== undefined,
    staleTime: 60_000,
  })
  // Not drawn before it is read: what is hidden would show for a moment.
  const loading = status.isPending || (installation !== null && kept.isPending)
  const answer = kept.data?.items ?? []
  const items = wholeMenu(
    answer.filter((x) => !x.mine),
    order
  )
  const mine = answer.filter((x) => x.mine)
  const boardEntry = (item: MenuItem): MenuEntry[] =>
    item.board
      ? [
          {
            ...item,
            to: `/tableaux/${item.id}`,
            label: item.board.name,
            icon: boardIcon(item.board.icon),
          },
        ]
      : []
  const entries = (sections: Section[], boards: boolean): MenuEntry[] =>
    items.flatMap((item) => {
      if (item.board) return boards ? boardEntry(item) : []
      const s = sections.find((x) => x.id === item.id)
      return s ? [{ ...s, hidden: item.hidden }] : []
    })
  const all = {
    home: entries(home, true),
    automations: entries(AUTOMATIONS, false),
    mine: mine.flatMap(boardEntry),
  }
  const drawn = (list: MenuEntry[]) =>
    loading ? [] : list.filter((e) => !e.hidden)
  return {
    ours,
    loading,
    /** Being read again: an entry not there yet may have been added since. */
    reading: status.isFetching || kept.isFetching,
    installation,
    canEdit: !!kept.data?.can_edit,
    items,
    mine,
    all,
    home: drawn([...all.home, ...all.mine]),
    automations: drawn(all.automations),
  }
}
