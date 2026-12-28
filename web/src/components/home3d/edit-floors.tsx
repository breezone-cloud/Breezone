import { useState } from "react"
import { useNavigate } from "react-router"
import { toast } from "sonner"
import {
  Bot,
  Box,
  Image,
  Layers,
  Plus,
  SquareDashed,
  Trash2,
} from "lucide-react"
import { errorText, number } from "@/lib/format"
import {
  altitudes,
  indoor,
  newId,
  newLevel,
  tidy,
  uncovered,
  withBuilding,
  withLevel,
  type Cover,
  type PlanLevel,
} from "@/lib/home-plan"
import { t, tn } from "@/lib/i18n"
import { withoutPieces } from "@/lib/import-plan"
import { withFloorAt } from "@/lib/plan-image"
import { cn } from "@/lib/utils"
import { Confirm } from "@/components/confirm"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { useEditing } from "./edit-context"
import { HomeView } from "./home-view"
import { DropFile, ImportDialog } from "./import-dialog"
import { modelGone } from "./level-models"
import { openImage } from "./opened-image"
import {
  ChoiceRow,
  Choices,
  Field,
  MetresInput,
  NameInput,
  Panel,
  PanelTitle,
} from "./parts"
import { keptImage } from "./read-image"
import { useRoomName } from "./use-home"

const COVERS: { id: Cover; label: string }[] = [
  { id: "roof", label: t("Toit") },
  { id: "terrace", label: t("Terrasse") },
  { id: "open", label: t("Vide") },
]

export function EditFloors() {
  const { plan, change, building, level, choose, go, devices, style } =
    useEditing()
  const roomName = useRoomName()
  const [openings, setOpenings] = useState(true)
  const [roofs, setRoofs] = useState(true)
  /** Where the new floor goes, in `levels`. */
  const [adding, setAdding] = useState<number | null>(null)
  const [picking, setPicking] = useState(false)
  const navigate = useNavigate()
  if (!building || !level) return null
  const { levels, ground } = building
  const index = levels.indexOf(level)
  const z = altitudes(building)
  const set = (c: Partial<PlanLevel>) =>
    change((p) => withLevel(p, level.id, (l) => ({ ...l, ...c })))
  const above = levels[index + 1] as PlanLevel | undefined
  // Two slopes cover the whole of the last floor: nothing to choose.
  const covered = !!level.model || (!above && building.roof !== "flat")
  const open = covered ? [] : uncovered(level, above)

  const add = (at: number, floor: PlanLevel) => {
    change((p) => withFloorAt(p, building.id, at, floor))
    setAdding(null)
    choose(floor.id)
  }
  const layAgain = async (id: string) => {
    try {
      const drawing = await keptImage(id)
      if (!drawing)
        return toast.error(
          t("Cette image est introuvable : ajoutez-la de nouveau.")
        )
      openImage({ drawing, to: { level: level.id }, again: true })
      navigate("/maison-3d/caler")
    } catch (e) {
      toast.error(errorText(e))
    }
  }
  const plus = (at: number, label: string, small = false) => (
    <Button
      variant="ghost"
      size={small ? "xs" : "sm"}
      className={cn(
        "text-primary",
        small && "h-4 opacity-60 hover:opacity-100"
      )}
      aria-label={label}
      onClick={() => setAdding(at)}
    >
      <Plus /> {!small && label}
    </Button>
  )
  return (
    <>
      <HomeView
        plan={plan}
        devices={devices}
        style={style}
        view={building.id}
        night={false}
        openings={openings}
        onOpenings={setOpenings}
        roofs={roofs}
        onRoofs={setRoofs}
        events={{}}
        className="h-[70dvh] lg:h-auto"
      />
      <Panel>
        <div className="grid gap-1">
          {plus(levels.length, t("Ajouter au-dessus"))}
          {[...levels].reverse().map((l, k) => {
            const i = levels.length - 1 - k
            return (
              <div key={l.id} className="grid gap-1">
                {k > 0 && plus(i + 1, t("Insérer un étage ici"), true)}
                <ChoiceRow
                  icon={<Layers />}
                  title={l.name}
                  detail={`${t("{n} m", { n: number(z[i], 2) })} · ${tn(
                    l.rooms.length,
                    "{n} pièce",
                    "{n} pièces"
                  )}`}
                  on={l.id === level.id}
                  onClick={() => choose(l.id)}
                />
              </div>
            )
          })}
          {plus(0, t("Ajouter en dessous"))}
        </div>
        <PanelTitle>{level.name}</PanelTitle>
        <Field label={t("Nom")}>
          <NameInput
            key={level.id}
            value={level.name}
            onChange={(name) => set({ name })}
          />
        </Field>
        <div className="grid grid-cols-2 gap-2">
          <Field label={t("Hauteur (m)")}>
            <MetresInput
              value={level.h}
              min={1.5}
              max={12}
              onChange={(h) => set({ h })}
            />
          </Field>
          <Field label={t("Épaisseur du sol (m)")}>
            <MetresInput
              value={level.slab}
              min={0.05}
              max={1}
              onChange={(slab) => set({ slab })}
            />
          </Field>
        </div>
        <Button variant="outline" onClick={() => go("rooms")}>
          <SquareDashed /> {t("Dessiner les pièces")}
        </Button>
        {level.model && (
          <ChoiceRow
            icon={<Box />}
            title={t("Modèle 3D")}
            detail={
              modelGone(level.model)
                ? t("Introuvable : importez-le de nouveau")
                : t("Affiché à la place des murs dessinés")
            }
            end={
              <Button
                variant="ghost"
                size="icon"
                aria-label={t("Retirer le modèle 3D")}
                title={t("Retirer le modèle 3D")}
                onClick={() =>
                  set({
                    model: undefined,
                    built: undefined,
                    items: withoutPieces(level.items),
                  })
                }
              >
                <Trash2 />
              </Button>
            }
          />
        )}
        {level.image ? (
          <ChoiceRow
            icon={<Image />}
            title={t("Image du plan")}
            detail={t("{w} × {d} m", {
              w: number(level.image.w, 1),
              d: number(level.image.d, 1),
            })}
            end={
              <span className="flex items-center">
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={() => void layAgain(level.image!.id)}
                >
                  {t("Caler")}
                </Button>
                <Button
                  variant="ghost"
                  size="icon"
                  aria-label={t("Retirer l’image du plan")}
                  title={t("Retirer l’image du plan")}
                  onClick={() => set({ image: undefined })}
                >
                  <Trash2 />
                </Button>
              </span>
            }
          />
        ) : (
          <Button variant="outline" onClick={() => setPicking(true)}>
            <Image /> {t("Ajouter une image du plan")}
          </Button>
        )}
        {open.length > 0 && (
          <>
            <PanelTitle>
              {above
                ? t("Non couvert par « {name} »", { name: above.name })
                : t("Au-dessus des pièces")}
            </PanelTitle>
            {open.map((u) => (
              <ChoiceRow
                key={u.room.id}
                title={roomName(u.room)}
                detail={t("{n} m²", { n: number(u.area, 1) })}
                end={
                  <Select
                    value={u.room.cover}
                    onValueChange={(cover) =>
                      set({
                        rooms: level.rooms.map((r) =>
                          r.id === u.room.id
                            ? { ...r, cover: cover as Cover }
                            : r
                        ),
                      })
                    }
                  >
                    <SelectTrigger
                      className="w-28"
                      aria-label={roomName(u.room)}
                    >
                      <SelectValue />
                    </SelectTrigger>
                    <SelectContent>
                      {COVERS.map((c) => (
                        <SelectItem key={c.id} value={c.id}>
                          {c.label}
                        </SelectItem>
                      ))}
                    </SelectContent>
                  </Select>
                }
              />
            ))}
          </>
        )}
        {index !== ground && (
          <Confirm
            title={t("Supprimer « {name} » ?", { name: level.name })}
            description={t(
              "Ses pièces et ses meubles sont effacés du plan, et ses modules en sont retirés."
            )}
            onConfirm={() => {
              change((p) =>
                tidy(
                  withBuilding(p, building.id, (b) => ({
                    ...b,
                    ground: index < b.ground ? b.ground - 1 : b.ground,
                    levels: b.levels.filter((l) => l.id !== level.id),
                  }))
                )
              )
              choose(levels[ground].id)
            }}
          >
            <Button variant="outline">
              <Trash2 /> {t("Supprimer")}
            </Button>
          </Confirm>
        )}
      </Panel>
      {picking && (
        <ImportDialog
          imageOnly
          title={t("Image du plan")}
          image={{ level: level.id }}
          onClose={() => setPicking(false)}
        />
      )}
      {adding !== null && (
        <AddFloor
          building={building.id}
          levels={levels}
          at={adding}
          ground={ground}
          onAdd={(l) => add(adding, l)}
          onClose={() => setAdding(null)}
        />
      )}
    </>
  )
}

function AddFloor({
  building,
  levels,
  at,
  ground,
  onAdd,
  onClose,
}: {
  building: string
  levels: PlanLevel[]
  at: number
  ground: number
  onAdd: (l: PlanLevel) => void
  onClose: () => void
}) {
  const navigate = useNavigate()
  const over = levels[at]
  const under = levels[at - 1]
  const near = at > ground ? under : over
  const [name, setName] = useState(
    !over
      ? levels.length - ground > 1
        ? t("Combles")
        : t("Étage")
      : !under
        ? at <= ground && ground > 0
          ? t("Cave")
          : t("Sous-sol")
        : t("Entresol")
  )
  const [from, setFrom] = useState<"same" | "empty" | "file">("same")
  const add = () =>
    onAdd(
      newLevel(
        name.trim() || t("Étage"),
        from === "empty"
          ? []
          : indoor(near).map((r, i) => ({
              id: newId("r"),
              name: t("Pièce {n}", { n: i + 1 }),
              poly: r.poly,
              cover: "roof",
            }))
      )
    )
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("Ajouter un étage")}</DialogTitle>
          <DialogDescription>
            {over && under
              ? t("Entre « {under} » et « {over} »", {
                  under: under.name,
                  over: over.name,
                })
              : under
                ? t("Au-dessus de « {name} »", { name: under.name })
                : t("En dessous de « {name} »", { name: over.name })}
          </DialogDescription>
        </DialogHeader>
        <Field label={t("Nom")}>
          <Input
            value={name}
            maxLength={60}
            onChange={(e) => setName(e.target.value)}
          />
        </Field>
        <div className="grid gap-1.5 text-sm font-medium">
          {t("Pièces")}
          <Choices
            label={t("Pièces")}
            value={from}
            choices={[
              {
                id: "same",
                label: t("Comme « {name} »", { name: near.name }),
              },
              { id: "empty", label: t("Aucune") },
              { id: "file", label: t("Fichier") },
            ]}
            onChange={setFrom}
          />
        </div>
        <ChoiceRow
          icon={<Bot />}
          title={t("Claude ou ChatGPT")}
          detail={t("Le plan est tracé d’après une photo")}
          onClick={() => navigate("/maison-3d/assistant")}
        />
        {from === "file" && (
          <DropFile
            model={{ building, place: `at:${at}`, name: name.trim() }}
            image={{ building, at, name: name.trim() || t("Étage") }}
          />
        )}
        <DialogFooter>
          <Button variant="outline" onClick={onClose}>
            {t("Annuler")}
          </Button>
          {from !== "file" && <Button onClick={add}>{t("Ajouter")}</Button>}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
