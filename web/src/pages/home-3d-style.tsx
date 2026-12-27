import { useEffect, useState } from "react"
import { Link, Navigate, useNavigate } from "react-router"
import { ArrowLeft, Check, Moon, Sun } from "lucide-react"
import type { HomePlan } from "@/lib/home-plan"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { backdrop } from "@/components/home3d/home-view"
import { useModels } from "@/components/home3d/level-models"
import { liveLook } from "@/components/home3d/looks"
import { Choices } from "@/components/home3d/parts"
import { HomeScene } from "@/components/home3d/scene"
import { STYLES, storedStyle, storeStyle } from "@/components/home3d/styles"
import {
  useHomePlan,
  useIsNight,
  useOwnDevices,
} from "@/components/home3d/use-home"
import { Skeleton } from "@/components/ui/skeleton"

/** The home drawn in each style, one after the other: a picture takes a while. */
function usePictures(plan: HomePlan | null | undefined, night: boolean) {
  const { list: devices, loading } = useOwnDevices()
  const [pictures, setPictures] = useState<Record<string, string>>({})
  // As the devices are when the page opens.
  const read = useModels(plan)
  const ready = !!plan?.buildings.length && !loading && read
  useEffect(() => {
    if (!ready || !plan) return
    let gone = false
    const box = document.createElement("div")
    box.style.cssText =
      "position:fixed;left:-3000px;top:0;width:720px;height:540px"
    document.body.append(box)
    const live = new Map(
      plan.devices.flatMap((p) => {
        const d = devices.find((x) => x.id === p.device_id)
        return d ? [[d.id, liveLook(d, p)] as const] : []
      })
    )
    const b = plan.buildings[0]
    const draw = async () => {
      for (const style of STYLES) {
        await new Promise((r) => setTimeout(r))
        if (gone) return
        try {
          const scene = new HomeScene(box, style)
          scene.update(plan, live, {
            view: b.levels[b.ground].id,
            night,
            openings: true,
            zoom: 0.92,
          })
          const picture = scene.picture()
          scene.dispose()
          setPictures((all) => ({ ...all, [`${style.id}-${night}`]: picture }))
        } catch {
          return
        }
      }
    }
    void draw()
    return () => {
      gone = true
      box.remove()
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ready, plan, night])
  return pictures
}

/** How this browser draws the home. */
export function Home3dStylePage() {
  const plan = useHomePlan()
  const navigate = useNavigate()
  const dark = useIsNight()
  const [asked, setAsked] = useState<boolean | null>(null)
  const night = asked ?? dark
  const pictures = usePictures(plan.data?.plan, night)
  const kept = storedStyle()
  if (plan.data && !plan.data.plan?.buildings.length)
    return <Navigate to="/maison-3d" replace />
  return (
    <>
      <Link
        to="/maison-3d"
        className="mb-2 inline-flex items-center gap-1.5 text-sm text-muted-foreground hover:text-foreground"
      >
        <ArrowLeft className="size-4" /> {t("Maison 3D")}
      </Link>
      <PageHeader
        title={t("Style de la maison")}
        actions={
          <Choices
            label={t("Lumière du jour")}
            value={night ? "night" : "day"}
            choices={[
              { id: "night", label: t("Nuit"), icon: Moon },
              { id: "day", label: t("Jour"), icon: Sun },
            ]}
            onChange={(v) => setAsked(v === "night")}
          />
        }
      />
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
        {STYLES.map((s) => {
          const picture = pictures[`${s.id}-${night}`]
          return (
            <button
              key={s.id}
              type="button"
              aria-pressed={s.id === kept}
              onClick={() => {
                storeStyle(s.id)
                navigate("/maison-3d")
              }}
              className={cn(
                "grid gap-2 rounded-3xl border bg-card p-2 pb-3 text-sm font-medium outline-none hover:border-primary/50 focus-visible:ring-2 focus-visible:ring-ring",
                s.id === kept && "border-primary ring-1 ring-primary"
              )}
            >
              <span
                className={cn(
                  "relative block aspect-4/3 overflow-hidden rounded-2xl",
                  backdrop(s.id, night)
                )}
              >
                {picture ? (
                  <img
                    src={picture}
                    alt=""
                    className="absolute inset-0 size-full object-cover"
                  />
                ) : (
                  <Skeleton className="absolute inset-0 rounded-none bg-white/10" />
                )}
              </span>
              <span className="flex items-center justify-center gap-1.5">
                {s.label}
                {s.id === kept && <Check className="size-4" aria-hidden />}
              </span>
            </button>
          )
        })}
      </div>
    </>
  )
}
