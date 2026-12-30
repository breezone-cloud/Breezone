import { useState } from "react"
import { GripVertical } from "lucide-react"
import { toast } from "sonner"
import type { DeviceView } from "@/lib/api"
import { deviceType, DeviceTypeIcon } from "@/lib/device-icons"
import { brand } from "@/lib/brands"
import { number } from "@/lib/format"
import {
  freeSpot,
  inside,
  levelOf,
  linkedItems,
  openingMiddle,
  round,
  type PlacedDevice,
  type PlanLevel,
  type PlanRoom,
  type Point,
} from "@/lib/home-plan"
import { t } from "@/lib/i18n"
import { useAllRooms } from "@/lib/selected-installation"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Slider } from "@/components/ui/slider"
import { DragIn } from "./drag-in"
import { useEditing } from "./edit-context"
import { HomeView, Tag, TAG } from "./home-view"
import {
  aimOf,
  aimsOf,
  firstHeight,
  guessLook,
  isLight,
  LOOK,
  looksFor,
  type LookId,
} from "./looks"
import {
  ChoiceRow,
  Choices,
  Field,
  Move,
  Panel,
  PanelTitle,
  Turn,
} from "./parts"
import type { HomeScene } from "./scene"
import { mainRoom, placeOf, useRoomName } from "./use-home"

/** Usual heights; none: under the ceiling. */
const HEIGHTS: { label: string; h: number | null }[] = [
  { label: t("Sol"), h: 0 },
  { label: t("Prise"), h: 0.3 },
  { label: t("Interrupteur"), h: 1.1 },
  { label: t("Haut du mur"), h: 2.15 },
  { label: t("Plafond"), h: null },
]
/** On the land nothing says how high one may go. */
const LAND_HEIGHT = 6
/** How far an arrow moves a device, in metres. */
const STEP = 0.05

/** What it is; its brand when it is of no known type. */
const typeOf = (d: DeviceView) => {
  const { id, label } = deviceType(d)
  return id === "other" ? brand(d.source) : label
}

export function EditDevices() {
  const { plan, change, building, level, choose, devices, style } = useEditing()
  const roomName = useRoomName()
  const rooms = useAllRooms().data
  const [scene, setScene] = useState<HomeScene | null>(null)
  const [land, setLand] = useState(!level)
  const [top, setTop] = useState(false)
  const [openings, setOpenings] = useState(true)
  const [chosen, setChosen] = useState<number | null>(null)

  const on = land || !level ? undefined : level.id
  const known = (id: number) => devices.find((d) => d.id === id)
  const placed = new Set(plan.devices.map((p) => p.device_id))
  /** Already seen on a piece of furniture: placing them too is a choice. */
  const linked = new Set(linkedItems(plan).map((i) => i.device_id))
  const left = devices
    .filter((d) => !placed.has(d.id))
    .sort((a, b) => Number(linked.has(a.id)) - Number(linked.has(b.id)))
  const here = plan.devices.flatMap((p) => {
    const d = p.level === on ? known(p.device_id) : undefined
    return d ? [{ p, d }] : []
  })
  const now = here.find((x) => x.d.id === chosen)
  const ceiling = on ? level!.h : LAND_HEIGHT

  const where = (p: PlacedDevice) => {
    const r = placeOf(plan, p.level, [p.x, p.y])?.room
    return r ? roomName(r) : p.level ? level!.name : t("Terrain")
  }
  const lookOf = (d: DeviceView, p?: PlacedDevice): LookId =>
    p?.look && LOOK.has(p.look) ? (p.look as LookId) : guessLook(d)
  const set = (p: PlacedDevice, key?: string) =>
    change(
      (plan) => ({
        ...plan,
        devices: plan.devices.map((x) => (x.device_id === p.device_id ? p : x)),
      }),
      key
    )
  const place = (d: DeviceView, [x, y]: Point, floor: string | undefined) => {
    const look = guessLook(d)
    // Not always the floor shown: a press goes to the room of the device.
    const target = floor && levelOf(plan, floor)?.level
    const h = target ? firstHeight(look, target.h) : 1
    const p: PlacedDevice = {
      device_id: d.id,
      ...(floor && { level: floor }),
      x: round(x),
      y: round(y),
      h: round(h),
      rot: 0,
    }
    const fitted = scene?.fit(p, look) ?? p
    change((plan) => ({ ...plan, devices: [...plan.devices, fitted] }))
    setChosen(d.id)
  }
  /** On a window still without a shutter, or away from the other devices of the room. */
  const spotIn = (d: DeviceView, r: PlanRoom, floor: PlanLevel): Point => {
    const taken = plan.devices
      .filter((p) => p.level === floor.id)
      .map((p): Point => [p.x, p.y])
    if (guessLook(d) === "shutter") {
      const edge = floor.openings
        .filter((o) => o.kind === "window")
        .map(openingMiddle)
        .filter(([x, y]) =>
          [-0.05, 0.05].some(
            (e) => inside(r.poly, [x + e, y]) || inside(r.poly, [x, y + e])
          )
        )
        .find(([x, y]) =>
          taken.every((q) => Math.hypot(q[0] - x, q[1] - y) > 0.3)
        )
      if (edge) return edge
    }
    return freeSpot(r.poly, taken)
  }
  const nowhere = () =>
    toast.error(
      on
        ? t("Déposez-le dans la maison, ou choisissez « Terrain ».")
        : t("Déposez-le sur le terrain.")
    )
  /** Without a place chosen: its room in the plan, else the largest of this floor. */
  const press = (d: DeviceView) => {
    let own: { r: PlanRoom; level: PlanLevel } | undefined
    for (const b of plan.buildings)
      for (const l of b.levels)
        for (const r of l.rooms)
          if (!own && d.room_id !== null && r.room_id === d.room_id)
            own = { r, level: l }
    if (own) {
      setLand(false)
      choose(own.level.id)
      return place(d, spotIn(d, own.r, own.level), own.level.id)
    }
    const main = on && mainRoom(plan, on)
    if (main) place(d, spotIn(d, main, level!), on)
    else if (!on) place(d, [plan.site.w / 2, plan.site.d - 2], undefined)
    else nowhere()
  }

  const icon = (d: DeviceView) => (
    <DeviceTypeIcon of={deviceType(d)} className="size-4" aria-hidden />
  )

  const settings = ({ p, d }: (typeof here)[number]) => {
    const look = lookOf(d, p)
    const height = (h: number) =>
      set({ ...p, h: round(Math.min(h, ceiling)) }, `height:${d.id}`)
    return (
      <>
        <PanelTitle>{d.name}</PanelTitle>
        <p className="-mt-2 text-xs text-muted-foreground">
          {typeOf(d)}
          <br />
          {where(p)}
        </p>
        {look !== "shutter" && (
          <>
            <div className="grid gap-2 text-sm font-medium">
              <span className="flex justify-between">
                {t("Hauteur")}
                <span className="tabular text-muted-foreground">
                  {t("{n} m", { n: number(p.h, 2) })}
                </span>
              </span>
              <Slider
                aria-label={t("Hauteur")}
                min={0}
                max={ceiling}
                step={0.05}
                value={[Math.min(p.h, ceiling)]}
                onValueChange={([h]) => height(h)}
              />
            </div>
            <div className="flex flex-wrap gap-1.5">
              {HEIGHTS.filter((x) => x.h !== null || on).map((x) => (
                <Button
                  key={x.label}
                  size="xs"
                  variant="secondary"
                  onClick={() => height(x.h ?? ceiling - 0.04)}
                >
                  {x.label}
                </Button>
              ))}
            </div>
          </>
        )}
        <Turn
          label={t("Orientation")}
          value={p.rot}
          step={15}
          onChange={(rot) => set({ ...p, rot }, `turn:${d.id}`)}
        />
        <Field label={t("Représentation")}>
          <Select
            value={look}
            onValueChange={(v) =>
              set({
                ...p,
                look: v,
                aim: undefined,
                h: round(on ? firstHeight(v, ceiling) : p.h),
              })
            }
          >
            <SelectTrigger className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {looksFor(d).map((l) => (
                <SelectItem key={l.id} value={l.id}>
                  {l.label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        </Field>
        {aimsOf(look).length > 0 && (
          <div className="grid gap-1.5 text-sm font-medium">
            {isLight(d) ? t("Sens de la lumière") : t("Sens de l’air")}
            <Choices
              label={isLight(d) ? t("Sens de la lumière") : t("Sens de l’air")}
              value={aimOf(look, p.aim)?.id ?? null}
              choices={aimsOf(look)}
              onChange={(aim) =>
                set({
                  ...p,
                  aim: aim === aimsOf(look)[0].id ? undefined : aim,
                })
              }
            />
          </div>
        )}
        <Move
          onMove={(right, near) => {
            const w = scene?.ways(p.level)
            if (!w) return
            const by = (k: 0 | 1) =>
              STEP * (right * w.right[k] + near * w.near[k])
            set(
              { ...p, x: round(p.x + by(0)), y: round(p.y + by(1)) },
              `move:${d.id}`
            )
          }}
        />
        <Button
          variant="outline"
          onClick={() => {
            change((plan) => ({
              ...plan,
              devices: plan.devices.filter((x) => x.device_id !== d.id),
            }))
            setChosen(null)
          }}
        >
          {t("Retirer du plan")}
        </Button>
      </>
    )
  }

  return (
    <>
      <Panel>
        <PanelTitle>{t("À placer")}</PanelTitle>
        {left.length > 0 && (
          <p className="text-xs text-muted-foreground">
            {t("Glissez un module dans la maison.")}
          </p>
        )}
        {left.map((d) => (
          <DragIn
            key={d.id}
            label={d.name}
            ghost={
              <span className="grid size-10 place-items-center rounded-full bg-primary text-primary-foreground">
                {icon(d)}
              </span>
            }
            onPress={() => press(d)}
            onDrop={(x, y) => {
              if (!scene?.covers(x, y)) return
              const spot = scene.spotAt(x, y, true)
              if (spot) place(d, [spot.x, spot.y], spot.level)
              else nowhere()
            }}
            className="flex shrink-0 cursor-grab items-center gap-3 rounded-2xl border px-3 py-2 text-left outline-none hover:bg-muted/50 focus-visible:ring-2 focus-visible:ring-ring"
          >
            <span className="grid size-8 shrink-0 place-items-center rounded-xl bg-muted text-muted-foreground">
              {icon(d)}
            </span>
            <span className="min-w-0 flex-1">
              <span className="block truncate text-sm font-medium">
                {d.name}
              </span>
              <span className="block truncate text-xs">{typeOf(d)}</span>
              <span className="block truncate text-xs text-muted-foreground">
                {linked.has(d.id)
                  ? t("Associé à un meuble")
                  : (rooms?.find((r) => r.id === d.room_id)?.name ??
                    t("Sans pièce"))}
              </span>
            </span>
            <GripVertical
              className="size-4 shrink-0 text-muted-foreground"
              aria-hidden
            />
          </DragIn>
        ))}
        {!left.length && (
          <p className="text-sm text-muted-foreground">
            {devices.length
              ? t("Tous les modules sont placés.")
              : t("Aucun module pour l’instant.")}
          </p>
        )}
        <PanelTitle>{t("Placés ici")}</PanelTitle>
        {here.map(({ p, d }) => (
          <ChoiceRow
            key={d.id}
            icon={icon(d)}
            title={d.name}
            detail={
              <>
                <span className="block truncate text-foreground">
                  {typeOf(d)}
                </span>
                {where(p)}
              </>
            }
            on={d.id === chosen}
            onClick={() => setChosen(d.id)}
          />
        ))}
        {!here.length && (
          <p className="text-sm text-muted-foreground">
            {t("Aucun module ici.")}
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
        edit="devices"
        selected={chosen}
        openings={openings}
        onOpenings={setOpenings}
        onScene={setScene}
        events={{ onDevice: setChosen, onDeviceMoved: (p) => set(p) }}
        labels={(scene) => (
          <>
            {on &&
              level!.rooms.map((r) => (
                <Tag
                  key={r.id}
                  scene={scene}
                  name={`room:${r.id}`}
                  className="text-xs font-medium text-foreground"
                >
                  {roomName(r)}
                </Tag>
              ))}
            {here.map(({ d }) => (
              <Tag
                key={d.id}
                scene={scene}
                name={`device:${d.id}`}
                title={d.name}
                onClick={() => setChosen(d.id)}
                className={cn(
                  TAG,
                  "grid size-8 place-items-center rounded-full p-0",
                  d.id === chosen && "bg-primary text-primary-foreground"
                )}
              >
                {icon(d)}
              </Tag>
            ))}
          </>
        )}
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
        {now ? (
          settings(now)
        ) : (
          <p className="text-sm text-muted-foreground">
            {t("Choisissez un module pour régler sa hauteur et son aspect.")}
          </p>
        )}
      </Panel>
    </>
  )
}
