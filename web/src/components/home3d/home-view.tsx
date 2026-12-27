import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react"
import { Eye, EyeOff, Loader2, Navigation } from "lucide-react"
import type { DeviceView } from "@/lib/api"
import type { HomePlan } from "@/lib/home-plan"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import { useModels } from "./level-models"
import { liveLook, type LiveLook } from "./looks"
import { FLOATING } from "./parts"
import { HomeScene, type SceneEvents, type SceneOptions } from "./scene"
import { styleOf, type StyleId } from "./styles"

/** Behind the home, by day and by night. */
const BACKDROP: Record<StyleId, [string, string]> = {
  soft: [
    "bg-[radial-gradient(circle_at_50%_30%,#dbe8fb,#93abd2_90%)]",
    "bg-[radial-gradient(circle_at_50%_38%,oklch(0.27_0.055_266),oklch(0.16_0.03_264)_75%)]",
  ],
  real: [
    "bg-[linear-gradient(#b9d3ea,#eef0ea)]",
    "bg-[linear-gradient(#0c1322,#1d2740)]",
  ],
  photo: [
    "bg-[linear-gradient(#d5dbe1,#f1efeb)]",
    "bg-[linear-gradient(#0d0f14,#1c1f26)]",
  ],
  model: [
    "bg-[radial-gradient(circle_at_50%_35%,#faf9f6,#d5d1c8_95%)]",
    "bg-[radial-gradient(circle_at_50%_35%,#3a3733,#171614_85%)]",
  ],
  drawing: ["bg-[#fdf1d6]", "bg-[#232c52]"],
  wire: [
    "bg-[radial-gradient(circle_at_50%_35%,#ffffff,#dbe7fb_95%)]",
    "bg-[radial-gradient(circle_at_50%_35%,#0e2a55,#061126_90%)]",
  ],
}

export const backdrop = (style: StyleId, night: boolean) =>
  BACKDROP[style][night ? 1 : 0]

/** A label kept by the scene over what it names. */
export function Tag({
  scene,
  name,
  children,
  className,
  title,
  onClick,
}: {
  scene: HomeScene
  /** See [HomeScene.tag]. */
  name: string
  children: ReactNode
  className?: string
  title?: string
  onClick?: () => void
}) {
  const ref = useCallback(
    (el: HTMLElement | null) => {
      scene.tag(name, el)
      return () => scene.tag(name, null)
    },
    [scene, name]
  )
  const look = cn("absolute top-0 left-0 whitespace-nowrap", className)
  if (!onClick)
    return (
      <span ref={ref} title={title} className={look}>
        {children}
      </span>
    )
  return (
    <button
      ref={ref}
      type="button"
      title={title}
      aria-label={title}
      onClick={onClick}
      className={cn(
        look,
        "pointer-events-auto outline-none focus-visible:ring-2 focus-visible:ring-ring"
      )}
    >
      {children}
    </button>
  )
}

export const TAG =
  "rounded-xl border border-white/10 bg-[oklch(0.17_0.03_262/78%)] px-2.5 py-1 text-center text-xs font-semibold leading-tight text-white"

/** What the placed devices show now. The same object while nothing changes: the picture stays. */
function useLiveLooks(plan: HomePlan, devices: DeviceView[]) {
  const text = JSON.stringify(
    plan.devices.flatMap((p) => {
      const d = devices.find((x) => x.id === p.device_id)
      return d ? [[d.id, liveLook(d, p)]] : []
    })
  )
  return useMemo(
    () => new Map(JSON.parse(text) as [number, LiveLook][]),
    [text]
  )
}

/** Shows or hides a part of the home. */
function Shown({
  on,
  onChange,
  children,
}: {
  on: boolean
  onChange: (v: boolean) => void
  children: ReactNode
}) {
  return (
    <Button
      size="sm"
      className={cn(FLOATING, "hover:bg-[oklch(0.25_0.03_262)]")}
      aria-pressed={on}
      onClick={() => onChange(!on)}
    >
      {on ? <Eye /> : <EyeOff />}
      {children}
    </Button>
  )
}

/** The home in 3D, as large as its place, with what the page puts over it. */
export function HomeView({
  plan,
  devices,
  style,
  events,
  onScene,
  labels,
  children,
  className,
  onOpenings,
  onRoofs,
  ...options
}: SceneOptions & {
  plan: HomePlan
  devices: DeviceView[]
  style: StyleId
  events: SceneEvents
  onScene?: (s: HomeScene | null) => void
  labels?: (scene: HomeScene, live: ReadonlyMap<number, LiveLook>) => ReactNode
  /** The buttons over the view. */
  children?: ReactNode
  className?: string
  onOpenings: (v: boolean) => void
  /** The roofs can be hidden; nothing is offered for a single floor. */
  onRoofs?: (v: boolean) => void
}) {
  const [scene, setScene] = useState<HomeScene | null>(null)
  const [failed, setFailed] = useState(false)
  const latest = useRef({ events, onScene })
  useEffect(() => {
    latest.current = { events, onScene }
  })
  const live = useLiveLooks(plan, devices)
  const ready = useModels(plan)

  const mount = useCallback(
    (el: HTMLDivElement | null) => {
      if (!el) return
      const on = () => latest.current.events
      let made: HomeScene
      try {
        made = new HomeScene(el, styleOf(style), {
          onBuilding: (id) => on().onBuilding?.(id),
          onRoom: (id) => on().onRoom?.(id),
          onDevice: (id) => on().onDevice?.(id),
          onItem: (id) => on().onItem?.(id),
          onBuildingMoved: (b) => on().onBuildingMoved?.(b),
          onItemMoved: (i) => on().onItemMoved?.(i),
          onDeviceMoved: (d) => on().onDeviceMoved?.(d),
          onModelsMoved: (x, y) => on().onModelsMoved?.(x, y),
        })
      } catch {
        // No WebGL: an old browser, or its graphics turned off.
        setFailed(true)
        return
      }
      setScene(made)
      latest.current.onScene?.(made)
      return () => {
        made.dispose()
        setScene(null)
        latest.current.onScene?.(null)
      }
    },
    [style]
  )

  const { view, night, openings, together, top, edit, selected, zoom } = options
  const { moving, roofs = true } = options
  const whole = view === "site" || plan.buildings.some((b) => b.id === view)
  useEffect(() => {
    if (!ready) return
    scene?.update(plan, live, {
      view,
      night,
      openings,
      roofs,
      together,
      top,
      edit,
      moving,
      selected,
      zoom,
    })
  }, [
    scene,
    ready,
    plan,
    live,
    view,
    night,
    openings,
    roofs,
    together,
    top,
    edit,
    moving,
    selected,
    zoom,
  ])

  return (
    <div
      className={cn(
        "relative min-h-0 min-w-0 overflow-hidden rounded-3xl border",
        backdrop(style, night),
        className
      )}
    >
      <div ref={mount} className="absolute inset-0" />
      {!ready && !failed && (
        <Loader2
          className="absolute top-1/2 left-1/2 size-6 -translate-1/2 animate-spin text-muted-foreground"
          aria-label={t("Chargement")}
        />
      )}
      {failed && (
        <p className="absolute inset-0 grid place-items-center p-6 text-center text-sm text-white">
          <span className={cn(FLOATING, "rounded-xl px-4 py-3")}>
            {t(
              "Ce navigateur ne peut pas afficher la 3D. Vérifiez que l’accélération graphique est activée."
            )}
          </span>
        </p>
      )}
      <div className="pointer-events-none absolute inset-0 overflow-hidden">
        {scene && labels?.(scene, live)}
      </div>
      {scene && view === "site" && (
        <span
          className={cn(
            FLOATING,
            "absolute bottom-3 left-3 grid w-12 justify-items-center gap-1 rounded-2xl py-2 text-xs"
          )}
        >
          <Tag scene={scene} name="north" className="static">
            <Navigation
              className="size-5 -rotate-45 fill-primary text-primary"
              aria-hidden
            />
          </Tag>
          {t("Nord")}
        </span>
      )}
      <div className="absolute right-3 bottom-3 flex flex-col items-end gap-2">
        {onRoofs && whole && (
          <Shown on={roofs} onChange={onRoofs}>
            {t("Toitures")}
          </Shown>
        )}
        <Shown on={openings} onChange={onOpenings}>
          {t("Portes et fenêtres")}
        </Shown>
      </div>
      {children}
    </div>
  )
}
