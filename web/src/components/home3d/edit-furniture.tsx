import { useMemo, useState } from "react"
import { useMutation } from "@tanstack/react-query"
import { Armchair, Copy, Loader2, Trash2, Ungroup } from "lucide-react"
import { toast } from "sonner"
import { errorText, number } from "@/lib/format"
import {
  freeSpot,
  newId,
  round,
  withLevel,
  type HomePlan,
  type PlanItem,
} from "@/lib/home-plan"
import { t } from "@/lib/i18n"
import { isPiece } from "@/lib/model-import"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { DragIn } from "./drag-in"
import { useEditing } from "./edit-context"
import { FURNITURE, FURNITURE_ROOMS } from "./furniture"
import { HomeView } from "./home-view"
import {
  inOneBlock,
  modelOf,
  separateFurniture,
  useModels,
} from "./level-models"
import {
  ChoiceRow,
  Choices,
  Field,
  MetresInput,
  Panel,
  PanelTitle,
  Turn,
} from "./parts"
import { DeviceSelect } from "./device-select"
import { isLight, itemAims } from "./looks"
import type { HomeScene } from "./scene"
import { useFurniturePictures } from "./thumbnails"
import { mainRoom, placeOf, useRoomName } from "./use-home"

const plain = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()

/** The plan with the furniture of a floor (none: of the land) changed. */
const withItems = (
  p: HomePlan,
  level: string | undefined,
  change: (items: PlanItem[]) => PlanItem[]
): HomePlan =>
  level
    ? withLevel(p, level, (l) => ({ ...l, items: change(l.items) }))
    : { ...p, site: { ...p.site, items: change(p.site.items) } }

export function EditFurniture() {
  const { plan, change, building, level, choose, devices, style } = useEditing()
  const roomName = useRoomName()
  const pictures = useFurniturePictures()
  // Drawn again once they are read: the names, the sizes and the button below come from them.
  useModels(plan)
  const [scene, setScene] = useState<HomeScene | null>(null)
  const [room, setRoom] = useState("all")
  const [search, setSearch] = useState("")
  const [land, setLand] = useState(!level)
  const [top, setTop] = useState(false)
  const [openings, setOpenings] = useState(true)
  const [chosen, setChosen] = useState<string | null>(null)

  const on = land || !level ? undefined : level.id
  const items = on ? level!.items : plan.site.items
  const item = items.find((i) => i.id === chosen)
  const shown = useMemo(
    () =>
      [...FURNITURE.values()].filter(
        (f) =>
          (room === "all" || f.room === room) &&
          plain(f.label).includes(plain(search.trim()))
      ),
    [room, search]
  )

  const label = (i: PlanItem) => {
    if (!isPiece(i.kind)) return FURNITURE.get(i.kind)?.label ?? t("Meuble")
    const own = modelOf(level?.model)?.find((p) => p.piece?.kind === i.kind)
    return own?.piece?.name || t("Meuble importé")
  }
  const boxOf = (i: PlanItem) =>
    scene?.sizeOf(i.kind, level?.model) ?? [1, 1, 1]
  const detail = (i: PlanItem) => {
    const [w, , d] = boxOf(i)
    const [sx, , sz] = i.scale ?? [1, 1, 1]
    return [
      where(i),
      devices.find((d) => d.id === i.device_id)?.name,
      isPiece(i.kind) &&
        t("{w} × {d} m", { w: number(w * sx, 1), d: number(d * sz, 1) }),
      i.rot && `${number(i.rot, 0)}°`,
    ]
      .filter(Boolean)
      .join(" · ")
  }
  const where = (i: PlanItem) => {
    const r = placeOf(plan, on, [i.x, i.y])?.room
    return r ? roomName(r) : on ? level!.name : t("Terrain")
  }
  const set = (i: PlanItem, key?: string) =>
    change(
      (p) => withItems(p, on, (all) => all.map((x) => (x.id === i.id ? i : x))),
      key
    )
  /** Kept between the walls of its room. */
  const held = (i: PlanItem) => scene?.hold(i, on) ?? i
  const add = (i: PlanItem) => {
    change((p) => withItems(p, on, (all) => [...all, held(i)]))
    setChosen(i.id)
  }
  const separate = useMutation({
    mutationFn: async ({ on, model }: { on: string; model: string }) => {
      // The button says it works before the browser is busy with it.
      await new Promise((r) => setTimeout(r, 50))
      return { on, from: model, ...(await separateFurniture(model)) }
    },
    onSuccess: ({ on, from, model, items }) =>
      change((p) =>
        withLevel(p, on, (l) =>
          l.model === from ? { ...l, model, items: [...l.items, ...items] } : l
        )
      ),
    onError: (e) => toast.error(errorText(e)),
  })
  const make = (kind: string, x: number, y: number): PlanItem => ({
    id: newId("i"),
    kind,
    x: round(x),
    y: round(y),
    rot: 0,
  })
  const press = (kind: string) => {
    const main = on && mainRoom(plan, on)
    if (main)
      return add(
        make(
          kind,
          ...freeSpot(
            main.poly,
            items.map((i) => [i.x, i.y])
          )
        )
      )
    if (!on) add(make(kind, plan.site.w / 2, Math.max(1, plan.site.d - 3)))
  }

  const picture = (kind: string, className: string) => {
    const src = pictures?.get(kind)
    return src ? (
      <img src={src} alt="" draggable={false} className={className} />
    ) : (
      <span className={cn("grid place-items-center", className)}>
        <Armchair className="size-5 text-muted-foreground" aria-hidden />
      </span>
    )
  }

  const settings = (i: PlanItem) => {
    const box = boxOf(i)
    const scale = i.scale ?? [1, 1, 1]
    const lamp = devices.some((d) => d.id === i.device_id && isLight(d))
    const size = (axis: 0 | 1 | 2, text: string) => (
      <Field label={text}>
        <MetresInput
          value={box[axis] * scale[axis]}
          min={0.05}
          max={20}
          onChange={(v) => {
            const next: [number, number, number] = [...scale]
            next[axis] = Math.max(0.02, Math.min(50, v / box[axis]))
            set(held({ ...i, scale: next }))
          }}
        />
      </Field>
    )
    return (
      <>
        <div className="flex items-center gap-3">
          {picture(i.kind, "h-12 w-16 object-contain")}
          <div className="min-w-0">
            <h2 className="truncate font-semibold">{label(i)}</h2>
            <p className="truncate text-xs text-muted-foreground">{where(i)}</p>
          </div>
        </div>
        <Turn
          label={t("Orientation")}
          value={i.rot}
          step={15}
          onChange={(rot) => set(held({ ...i, rot }), `turn:${i.id}`)}
        />
        <div className="grid grid-cols-3 gap-2">
          {size(0, t("Largeur"))}
          {size(2, t("Profondeur"))}
          {size(1, t("Hauteur"))}
        </div>
        <p className="text-xs text-muted-foreground">
          {t("Dimensions en mètres.")}
        </p>
        <DeviceSelect
          devices={devices}
          car={i.kind === "car"}
          value={i.device_id}
          onChange={(device_id) => set({ ...i, device_id, aim: undefined })}
        />
        {lamp && (
          <div className="grid gap-1.5 text-sm font-medium">
            {t("Sens de la lumière")}
            <Choices
              label={t("Sens de la lumière")}
              value={i.aim ?? itemAims[0].id}
              choices={itemAims}
              onChange={(aim) =>
                set({ ...i, aim: aim === itemAims[0].id ? undefined : aim })
              }
            />
          </div>
        )}
        <div className="grid grid-cols-2 gap-2">
          <Button
            variant="outline"
            onClick={() =>
              add({
                ...i,
                id: newId("i"),
                x: i.x + 0.6,
                y: i.y + 0.6,
                device_id: undefined,
                aim: undefined,
              })
            }
          >
            <Copy /> {t("Dupliquer")}
          </Button>
          <Button
            variant="outline"
            onClick={() => {
              change((p) =>
                withItems(p, on, (all) => all.filter((x) => x.id !== i.id))
              )
              setChosen(null)
            }}
          >
            <Trash2 /> {t("Supprimer")}
          </Button>
        </div>
        <Button variant="ghost" onClick={() => setChosen(null)}>
          {t("Voir les meubles placés")}
        </Button>
      </>
    )
  }

  return (
    <>
      <Panel>
        <Input
          type="search"
          value={search}
          placeholder={t("Chercher un meuble")}
          aria-label={t("Chercher un meuble")}
          onChange={(e) => setSearch(e.target.value)}
          className="shrink-0"
        />
        <div className="flex shrink-0 flex-wrap gap-1.5">
          {[{ id: "all", label: t("Tout") }, ...FURNITURE_ROOMS].map((r) => (
            <Button
              key={r.id}
              size="xs"
              variant={room === r.id ? "default" : "secondary"}
              aria-pressed={room === r.id}
              onClick={() => setRoom(r.id)}
            >
              {r.label}
            </Button>
          ))}
        </div>
        <div className="grid grid-cols-2 gap-2">
          {shown.map((f) => (
            <DragIn
              key={f.id}
              label={f.label}
              ghost={picture(f.id, "w-28")}
              onPress={() => press(f.id)}
              onDrop={(x, y) => {
                if (!scene?.covers(x, y)) return
                const spot = scene.spotAt(x, y)
                if (spot) add(make(f.id, spot.x, spot.y))
                else
                  toast.error(
                    on
                      ? t(
                          "Déposez-le dans la maison, ou choisissez « Terrain »."
                        )
                      : t("Déposez-le sur le terrain.")
                  )
              }}
              className="grid cursor-grab gap-1 rounded-xl border bg-muted/30 p-1.5 text-center text-xs outline-none hover:border-primary focus-visible:ring-2 focus-visible:ring-ring"
            >
              {picture(f.id, "aspect-4/3 w-full")}
              <span className="truncate">{f.label}</span>
            </DragIn>
          ))}
        </div>
        {!shown.length && (
          <p className="text-sm text-muted-foreground">
            {t("Aucun meuble trouvé.")}
          </p>
        )}
      </Panel>
      <HomeView
        plan={plan}
        devices={devices}
        style={style}
        view={on ?? "site"}
        night={false}
        top={top}
        edit="furniture"
        selected={chosen}
        openings={openings}
        onOpenings={setOpenings}
        onScene={setScene}
        events={{
          onItem: setChosen,
          onItemMoved: (i) => set(i),
        }}
        className="h-[70dvh] lg:h-auto"
      >
        <Choices
          floating
          vertical
          label={t("Étage")}
          value={on ?? "site"}
          choices={[
            ...(building?.levels ?? [])
              .map((l) => ({ id: l.id, label: l.name }))
              .reverse(),
            { id: "site", label: t("Terrain") },
          ]}
          onChange={(id) => {
            setChosen(null)
            setLand(id === "site")
            if (id !== "site") choose(id)
          }}
          className="absolute top-3 left-3 max-h-[60%]"
        />
        <Choices
          floating
          label={t("Vue")}
          value={top ? "top" : "3d"}
          choices={[
            { id: "3d", label: t("3D") },
            { id: "top", label: t("Dessus") },
          ]}
          onChange={(v) => setTop(v === "top")}
          className="absolute top-3 right-3"
        />
      </HomeView>
      <Panel>
        {item ? (
          settings(item)
        ) : (
          <>
            {on && inOneBlock(level!.model) && (
              <Button
                variant="outline"
                disabled={separate.isPending}
                onClick={() => separate.mutate({ on, model: level!.model! })}
              >
                {separate.isPending ? (
                  <Loader2 className="animate-spin" />
                ) : (
                  <Ungroup />
                )}
                {t("Séparer les meubles importés")}
              </Button>
            )}
            <PanelTitle>{t("Placés ici")}</PanelTitle>
            {items.map((i) => (
              <ChoiceRow
                key={i.id}
                title={label(i)}
                detail={detail(i)}
                onClick={() => setChosen(i.id)}
              />
            ))}
            {!items.length && (
              <p className="text-sm text-muted-foreground">
                {t("Glissez un meuble depuis le catalogue.")}
              </p>
            )}
          </>
        )}
      </Panel>
    </>
  )
}
