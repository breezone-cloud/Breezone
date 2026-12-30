import { useEffect, useMemo, useState } from "react"
import { Navigate, useLocation, useNavigate, useParams } from "react-router"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import { ArrowLeft, Loader2, Redo2, Undo2, Upload } from "lucide-react"
import { toast } from "sonner"
import { api, ApiError } from "@/lib/api"
import { errorText } from "@/lib/format"
import {
  levelOf,
  tidy,
  type HomePlan,
  type HomePlanView,
} from "@/lib/home-plan"
import { t } from "@/lib/i18n"
import {
  changeDraft,
  draftSaved,
  dropDraft,
  redoDraft,
  undoDraft,
  type Draft,
} from "@/lib/plan-draft"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { ConfirmDialog } from "@/components/confirm"
import {
  EditContext,
  type Editing,
  type EditTab,
} from "@/components/home3d/edit-context"
import { EditDevices } from "@/components/home3d/edit-devices"
import { EditFloors } from "@/components/home3d/edit-floors"
import { EditFurniture } from "@/components/home3d/edit-furniture"
import { EditLand } from "@/components/home3d/edit-land"
import { EditRooms } from "@/components/home3d/edit-rooms"
import { ImportDialog } from "@/components/home3d/import-dialog"
import { Choices } from "@/components/home3d/parts"
import { storedStyle, styleOf } from "@/components/home3d/styles"
import {
  PLAN_KEY,
  useOpenDraft,
  useOwnDevices,
} from "@/components/home3d/use-home"
import { PROPOSAL_KEY } from "@/components/home3d/use-proposal"
import { Button } from "@/components/ui/button"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { BrandLoader } from "@/components/brand"
import { WORK } from "./home-3d"

const TABS: { id: EditTab; path: string; label: string }[] = [
  { id: "land", path: "terrain", label: t("Terrain") },
  { id: "floors", path: "etages", label: t("Étages") },
  { id: "rooms", path: "pieces", label: t("Pièces") },
  { id: "furniture", path: "meubles", label: t("Meubles") },
  { id: "devices", path: "modules", label: t("Modules") },
]

/** Draws the home: its land, its floors, its rooms, and where the devices are. */
export function Home3dEditPage() {
  const { view, draft, dirty } = useOpenDraft()
  const data = view.data
  if (data && (!data.can_edit || data.unreadable))
    return <Navigate to="/maison-3d" replace />
  if (!draft || !data)
    return (
      <>
        <PageHeader title={t("Modifier la maison")} />
        {view.error ? (
          <p className="text-sm text-muted-foreground">
            {errorText(view.error)}
          </p>
        ) : (
          <BrandLoader label={t("Chargement")} className="h-[60dvh]" />
        )}
      </>
    )
  return <Editor draft={draft} dirty={dirty} />
}

function Editor({ draft, dirty }: { draft: Draft; dirty: boolean }) {
  const { plan, cuts, revision } = draft
  const { tab: path } = useParams()
  const tab = TABS.find((x) => x.path === path) ?? TABS[0]
  const navigate = useNavigate()
  const qc = useQueryClient()
  const { list: devices } = useOwnDevices()
  const [wanted, setWanted] = useState<string | null>(
    // The floor another page just drew something on.
    (useLocation().state as { level?: string } | null)?.level ?? null
  )
  const [leaving, setLeaving] = useState(false)
  const [importing, setImporting] = useState(false)
  /** The plan another page saved meanwhile. */
  const [other, setOther] = useState<HomePlanView | null>(null)

  const save = useMutation({
    mutationFn: ({ sent, over }: { sent: HomePlan; over: number }) =>
      api.saveHomePlan(tidy(sent), over, draft.proposal),
    onSuccess: (view, { sent }) => {
      const all = draftSaved(sent, view.revision)
      qc.setQueryData(PLAN_KEY, view)
      void qc.invalidateQueries({ queryKey: PROPOSAL_KEY })
      if (all) navigate("/maison-3d")
      toast.success(t("Maison enregistrée"))
    },
    onError: async (e) => {
      if (!(e instanceof ApiError && e.status === 409))
        return void toast.error(errorText(e))
      try {
        setOther(await api.homePlan())
      } catch (e) {
        toast.error(errorText(e))
      }
    },
  })

  const building =
    plan.buildings.find((b) => b.id === wanted) ??
    levelOf(plan, wanted ?? undefined)?.building ??
    plan.buildings[0] ??
    null
  const level = building
    ? (building.levels.find((l) => l.id === wanted) ??
      building.levels[building.ground])
    : null

  useEffect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.altKey || !(e.metaKey || e.ctrlKey)) return
      const key = e.key.toLowerCase()
      const redo = (key === "z" && e.shiftKey) || (key === "y" && e.ctrlKey)
      if (!redo && key !== "z") return
      // A text being typed has its own history.
      if ((e.target as HTMLElement).closest("input, textarea, [role=dialog]"))
        return
      e.preventDefault()
      if (redo) redoDraft()
      else undoDraft()
    }
    addEventListener("keydown", on)
    return () => removeEventListener("keydown", on)
  }, [])

  // The pictures that take a while to get finer would start again at each change.
  const kept = storedStyle()
  const style = styleOf(kept).still ? "real" : kept
  const editing = useMemo<Editing>(
    () => ({
      plan,
      cuts,
      change: changeDraft,
      building,
      level,
      choose: setWanted,
      go: (id) =>
        navigate(`/maison-3d/modifier/${TABS.find((x) => x.id === id)!.path}`),
      devices,
      style,
    }),
    [plan, cuts, building, level, navigate, devices, style]
  )

  const leave = () => {
    dropDraft()
    navigate("/maison-3d")
  }
  const needsBuilding = tab.id === "floors" || tab.id === "rooms"
  return (
    <EditContext.Provider value={editing}>
      <PageHeader
        title={
          <span className="inline-flex items-center gap-2">
            <Button
              variant="ghost"
              size="icon"
              aria-label={t("Retour")}
              onClick={() => (dirty ? setLeaving(true) : leave())}
            >
              <ArrowLeft />
            </Button>
            {t("Modifier la maison")}
          </span>
        }
        actions={
          <>
            {tab.id !== "land" && plan.buildings.length > 1 && building && (
              <Select value={building.id} onValueChange={setWanted}>
                <SelectTrigger aria-label={t("Bâtiment")}>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {plan.buildings.map((b) => (
                    <SelectItem key={b.id} value={b.id}>
                      {b.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}
            <Choices
              label={t("Partie de la maison")}
              value={tab.id}
              choices={TABS}
              onChange={editing.go}
            />
            <Button
              variant="outline"
              size="icon"
              aria-label={t("Annuler la dernière modification")}
              title={t("Annuler la dernière modification")}
              disabled={!draft.past.length}
              onClick={undoDraft}
            >
              <Undo2 />
            </Button>
            <Button
              variant="outline"
              size="icon"
              aria-label={t("Rétablir la dernière modification")}
              title={t("Rétablir la dernière modification")}
              disabled={!draft.future.length}
              onClick={redoDraft}
            >
              <Redo2 />
            </Button>
            <Button variant="outline" onClick={() => setImporting(true)}>
              <Upload /> {t("Importer")}
            </Button>
            <Button
              disabled={!draft.dirty || save.isPending}
              onClick={() => save.mutate({ sent: plan, over: revision })}
            >
              {save.isPending && <Loader2 className="animate-spin" />}
              {t("Enregistrer")}
            </Button>
          </>
        }
      />
      <div
        className={cn(
          WORK,
          tab.id === "furniture" || tab.id === "devices"
            ? "lg:grid-cols-[15rem_minmax(0,1fr)_20.5rem]"
            : "lg:grid-cols-[minmax(0,1fr)_22rem]"
        )}
      >
        {needsBuilding && !building ? (
          <p className="text-sm text-muted-foreground">
            {t("Ajoutez d’abord un bâtiment sur le terrain.")}
          </p>
        ) : (
          <>
            {tab.id === "land" && <EditLand />}
            {tab.id === "floors" && <EditFloors />}
            {tab.id === "rooms" && <EditRooms />}
            {tab.id === "furniture" && <EditFurniture key={building?.id} />}
            {tab.id === "devices" && <EditDevices key={building?.id} />}
          </>
        )}
      </div>
      {importing && (
        <ImportDialog
          model={building ? { building: building.id } : undefined}
          image={level ? { level: level.id } : undefined}
          onClose={() => setImporting(false)}
        />
      )}
      <ConfirmDialog
        open={leaving}
        title={t("Abandonner les modifications ?")}
        description={t("Elles n’ont pas été enregistrées.")}
        onCancel={() => setLeaving(false)}
        onConfirm={leave}
      />
      <ConfirmDialog
        open={other !== null}
        title={t("Le plan a été modifié entre-temps")}
        description={t(
          "Confirmer le remplace par votre version. Annuler laisse vos modifications ici, sans les enregistrer."
        )}
        onCancel={() => setOther(null)}
        onConfirm={() => {
          setOther(null)
          if (other) save.mutate({ sent: plan, over: other.revision })
        }}
      />
    </EditContext.Provider>
  )
}
