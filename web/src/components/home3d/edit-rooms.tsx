import { useMemo } from "react"
import { ScanSearch } from "lucide-react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { api } from "@/lib/api"
import { errorText } from "@/lib/format"
import {
  heldOpenings,
  indoor,
  normalize,
  withLevel,
  type FloorKind,
  type PlanRoom,
} from "@/lib/home-plan"
import { t, tn } from "@/lib/i18n"
import { imageCorners, imageTransform } from "@/lib/plan-image"
import { unknownWindows, withWindows } from "@/lib/model-openings"
import { builtAfter } from "@/lib/model-walls"
import { useOwnRooms } from "@/lib/selected-installation"
import { Button } from "@/components/ui/button"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { Switch } from "@/components/ui/switch"
import { useEditing } from "./edit-context"
import { windowsIn } from "./level-models"
import { useModelPicture } from "./model-picture"
import { Choices, Field, NameInput } from "./parts"
import { imageUrl } from "./read-image"
import { RoomsEditor } from "./rooms-editor"
import { useRoomName } from "./use-home"

const FLOORS: { id: FloorKind; label: string }[] = [
  { id: "wood", label: t("Parquet") },
  { id: "tile", label: t("Carrelage") },
  { id: "concrete", label: t("Béton") },
  { id: "deck", label: t("Bois extérieur") },
  { id: "grass", label: t("Pelouse") },
]

const NONE = "none"
const NEW = "new"

export function EditRooms() {
  const { plan, cuts, change, building, level, choose } = useEditing()
  const roomName = useRoomName()
  const model = useModelPicture(plan, level)
  const image = level?.image
  const { data: imageAt } = useQuery({
    queryKey: ["home-image", image?.id],
    queryFn: () => imageUrl(image!.id),
    enabled: !!image,
    staleTime: Infinity,
  })
  // The same as long as the image does not move: the drawing would move under the pointer.
  const around = useMemo(
    () => (image ? imageCorners(image) : undefined),
    [image]
  )
  /** What the window tool may point at; `model`: once it is read. */
  const [file, drawn] = [level?.model, level?.rooms]
  const glass = useMemo(
    () => (model && file && drawn ? windowsIn(file, drawn, true) : []),
    [model, file, drawn]
  )
  if (!building || !level) return null
  const i = building.levels.indexOf(level)
  const under =
    building.levels[i > building.ground ? i - 1 : i + 1] ??
    building.levels[i - 1]
  const set = (id: string, c: Partial<PlanRoom>) =>
    change((p) =>
      withLevel(p, level.id, (l) => {
        const rooms = l.rooms.map((r) => (r.id === id ? { ...r, ...c } : r))
        if (!("out" in c)) return { ...l, rooms }
        // Without walls: its doors and windows go with them.
        const walled = normalize(indoor({ ...l, rooms }))
        const openings = heldOpenings(walled, l.openings)
        const built = l.built && builtAfter(l, { rooms, openings })
        return { ...l, rooms, openings, built }
      })
    )
  const taken = new Set(
    plan.buildings.flatMap((b) =>
      b.levels.flatMap((l) => l.rooms.map((r) => r.room_id))
    )
  )
  const detect = () => {
    const all = windowsIn(level.model!, level.rooms)
    const found = unknownWindows(all, level.openings)
    if (!found.length)
      return all.length
        ? toast.info(t("Aucune autre fenêtre trouvée."))
        : toast.error(
            t("Aucune fenêtre trouvée. Ajoutez-les avec l’outil « Fenêtre ».")
          )
    change((p) => withLevel(p, level.id, (l) => withWindows(l, found)))
    toast.success(
      tn(found.length, "{n} fenêtre trouvée.", "{n} fenêtres trouvées.")
    )
  }
  return (
    <RoomsEditor
      // Another floor: nothing chosen yet.
      key={level.id}
      level={level}
      under={under}
      behind={
        (model || (image && imageAt)) && (
          <>
            {model && (
              <image
                href={model.url}
                x={model.box.x0}
                y={model.box.y0}
                width={model.box.x1 - model.box.x0}
                height={model.box.y1 - model.box.y0}
                preserveAspectRatio="none"
                opacity={0.45}
              />
            )}
            {image && imageAt && (
              <image
                href={imageAt}
                x={-image.w / 2}
                y={-image.d / 2}
                width={image.w}
                height={image.d}
                preserveAspectRatio="none"
                transform={imageTransform(image)}
                opacity={0.45}
                // A white paper would hide the light walls drawn over it.
                className="dark:invert"
              />
            )}
          </>
        )
      }
      around={around}
      nameOf={roomName}
      actions={
        model && (
          <Button variant="outline" onClick={detect}>
            <ScanSearch /> {t("Détecter les fenêtres")}
          </Button>
        )
      }
      glass={unknownWindows(glass, level.openings)}
      onGlass={(o) =>
        change((p) => withLevel(p, level.id, (l) => withWindows(l, [o])))
      }
      erased={level.model ? (level.built?.erased ?? []) : undefined}
      onErased={(erased) =>
        change((p) =>
          withLevel(p, level.id, (l) => ({
            ...l,
            built: { ...builtAfter(l, l)!, erased },
          }))
        )
      }
      cuts={cuts[level.id]}
      onChange={(c, left) =>
        change(
          (p) =>
            c
              ? withLevel(p, level.id, (l) => ({
                  ...l,
                  ...c,
                  built: builtAfter(l, { ...l, ...c }),
                }))
              : p,
          "",
          left && { level: level.id, cuts: left }
        )
      }
      roomSettings={(r) => (
        <RoomSettings
          key={r.id}
          room={r}
          name={roomName(r)}
          taken={taken}
          onChange={(c) => set(r.id, c)}
        />
      )}
    >
      {building.levels.length > 1 && (
        <Choices
          floating
          vertical
          label={t("Étage")}
          value={level.id}
          choices={building.levels
            .map((l) => ({ id: l.id, label: l.name }))
            .reverse()}
          onChange={choose}
          className="absolute bottom-3 left-3 max-h-[60%]"
        />
      )}
    </RoomsEditor>
  )
}

function RoomSettings({
  room,
  name,
  taken,
  onChange,
}: {
  room: PlanRoom
  name: string
  /** The rooms of Breezone already in the plan. */
  taken: ReadonlySet<number | undefined>
  onChange: (c: Partial<PlanRoom>) => void
}) {
  const qc = useQueryClient()
  const rooms = useOwnRooms() ?? []
  const create = useMutation({
    mutationFn: () =>
      api.createRoom({ name: room.name, position: rooms.length }),
    onSuccess: (r) => {
      onChange({ room_id: r.id, name: r.name })
      return qc.invalidateQueries({ queryKey: ["rooms"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const linked = room.room_id !== undefined
  return (
    <>
      <Field label={t("Pièce de Breezone")}>
        <Select
          value={linked ? String(room.room_id) : NONE}
          disabled={create.isPending}
          onValueChange={(v) => {
            if (v === NEW) return create.mutate()
            const r = rooms.find((x) => String(x.id) === v)
            onChange(
              r ? { room_id: r.id, name: r.name } : { room_id: undefined, name }
            )
          }}
        >
          <SelectTrigger className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={NONE}>{t("Aucune")}</SelectItem>
            {rooms
              .filter((r) => r.id === room.room_id || !taken.has(r.id))
              .map((r) => (
                <SelectItem key={r.id} value={String(r.id)}>
                  {r.name}
                </SelectItem>
              ))}
            {!linked && (
              <>
                <SelectSeparator />
                <SelectItem value={NEW}>
                  {t("Créer « {name} »", { name: room.name })}
                </SelectItem>
              </>
            )}
          </SelectContent>
        </Select>
      </Field>
      {!linked && (
        <Field label={t("Nom")}>
          <NameInput
            value={room.name}
            onChange={(v) => onChange({ name: v })}
          />
        </Field>
      )}
      <Field label={t("Sol")}>
        <Select
          value={room.floor ?? (room.out ? "grass" : "wood")}
          onValueChange={(v) => onChange({ floor: v as FloorKind })}
        >
          <SelectTrigger className="w-full">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {FLOORS.map((f) => (
              <SelectItem key={f.id} value={f.id}>
                {f.label}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </Field>
      <label className="flex items-center justify-between gap-3 text-sm font-medium">
        {t("Extérieure, sans murs")}
        <Switch
          checked={!!room.out}
          onCheckedChange={(on) => onChange({ out: on || undefined })}
        />
      </label>
    </>
  )
}
