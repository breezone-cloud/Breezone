import { useState } from "react"
import { useNavigate } from "react-router"
import { useMutation, useQueryClient } from "@tanstack/react-query"
import {
  closestCenter,
  DndContext,
  KeyboardSensor,
  PointerSensor,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core"
import {
  SortableContext,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable"
import { CSS } from "@dnd-kit/utilities"
import { GripVertical, Pencil, Plus, Trash2 } from "lucide-react"
import { toast } from "sonner"
import { menuKey, useMenu, type MenuEntry } from "@/hooks/use-menu"
import { api, type MenuItem, type MenuView } from "@/lib/api"
import { BOARD_ICONS } from "@/lib/board-icons"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import { movedEntry } from "@/lib/menu"
import { cn } from "@/lib/utils"
import { Confirm } from "@/components/confirm"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Skeleton } from "@/components/ui/skeleton"
import { Switch } from "@/components/ui/switch"

function Row({
  entry,
  onShown,
  onEdit,
  onDelete,
}: {
  entry: MenuEntry
  onShown: (shown: boolean) => void
  onEdit: () => void
  onDelete: () => void
}) {
  const {
    attributes,
    listeners,
    setNodeRef,
    transform,
    transition,
    isDragging,
  } = useSortable({ id: entry.id })
  const { label, hidden, board, mine, icon: Icon } = entry
  return (
    <li
      ref={setNodeRef}
      style={{ transform: CSS.Translate.toString(transform), transition }}
      className={cn(
        "flex min-h-14 items-center gap-3 rounded-2xl border bg-card px-3 py-2",
        isDragging && "relative z-10 shadow-lg"
      )}
    >
      <button
        type="button"
        className="cursor-grab touch-none rounded-full p-1 text-muted-foreground hover:text-foreground active:cursor-grabbing"
        aria-label={t("Déplacer « {name} »", { name: label })}
        {...attributes}
        {...listeners}
      >
        <GripVertical className="size-4" />
      </button>
      <span
        className={cn(
          "grid size-9 shrink-0 place-items-center rounded-xl bg-muted text-muted-foreground",
          hidden && "opacity-50"
        )}
      >
        <Icon className="size-4.5" />
      </span>
      <div className={cn("grid min-w-0 flex-1", hidden && "opacity-50")}>
        <span className="truncate text-sm font-medium">{label}</span>
        {board && (
          <span className="text-xs text-muted-foreground">
            {t("Tableau de bord")}
          </span>
        )}
      </div>
      {board && (
        <div className="flex">
          <Button
            variant="ghost"
            size="icon"
            aria-label={t("Modifier « {name} »", { name: label })}
            onClick={onEdit}
          >
            <Pencil />
          </Button>
          <Confirm
            title={t("Supprimer « {name} » ?", { name: label })}
            description={
              mine
                ? t("Ses blocs sont supprimés.")
                : t("Ses blocs sont supprimés pour tout le monde.")
            }
            onConfirm={onDelete}
          >
            <Button
              variant="ghost"
              size="icon"
              aria-label={t("Supprimer « {name} »", { name: label })}
            >
              <Trash2 />
            </Button>
          </Confirm>
        </div>
      )}
      <Switch
        checked={!hidden}
        onCheckedChange={onShown}
        aria-label={t("Afficher « {name} »", { name: label })}
      />
    </li>
  )
}

/** The name and the icon of a dashboard, new or not. */
function BoardDialog({
  board,
  busy,
  onClose,
  onDone,
}: {
  board?: { name: string; icon: string }
  busy: boolean
  onClose: () => void
  onDone: (board: { name: string; icon: string }) => void
}) {
  const [name, setName] = useState(board?.name ?? "")
  const [icon, setIcon] = useState(board?.icon ?? "dashboard")
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-lg" aria-describedby={undefined}>
        <form
          className="grid gap-5"
          onSubmit={(e) => {
            e.preventDefault()
            onDone({ name: name.trim(), icon })
          }}
        >
          <DialogHeader>
            <DialogTitle>
              {board
                ? t("Modifier le tableau de bord")
                : t("Ajouter un tableau de bord")}
            </DialogTitle>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="board-name">{t("Nom")}</Label>
            <Input
              id="board-name"
              value={name}
              maxLength={60}
              autoFocus
              onChange={(e) => setName(e.target.value)}
            />
          </div>
          <div className="grid gap-2">
            <Label id="board-icon">{t("Icône")}</Label>
            <div
              role="radiogroup"
              aria-labelledby="board-icon"
              className="flex flex-wrap gap-2"
            >
              {Object.entries(BOARD_ICONS).map(
                ([id, { icon: Icon, label }]) => (
                  <button
                    key={id}
                    type="button"
                    role="radio"
                    aria-checked={icon === id}
                    aria-label={label}
                    title={label}
                    onClick={() => setIcon(id)}
                    className={cn(
                      "grid size-11 place-items-center rounded-xl border text-muted-foreground hover:text-foreground",
                      icon === id && "border-primary text-primary"
                    )}
                  >
                    <Icon className="size-4.5" />
                  </button>
                )
              )}
            </div>
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              {t("Annuler")}
            </Button>
            <Button type="submit" disabled={!name.trim() || busy}>
              {board ? t("Enregistrer") : t("Ajouter")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}

/** Arranges the menu of everyone, or (`mine`) the user's own dashboards. */
function useMenuEditor(mine: boolean) {
  const menu = useMenu()
  const qc = useQueryClient()
  const navigate = useNavigate()
  const [dialog, setDialog] = useState<{ entry?: MenuEntry } | null>(null)
  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 4 } }),
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates })
  )
  const id = menu.installation?.id
  const key = menuKey(id)
  const again = () => qc.invalidateQueries({ queryKey: key })
  const failed = (e: unknown) => {
    toast.error(errorText(e))
    void again()
  }

  const save = useMutation({
    mutationFn: (items: MenuItem[]) => api.saveMenu(id!, items, mine),
    // One after the other: the last change asked is the one kept.
    scope: { id: "menu" },
    onMutate: (items) => {
      void qc.cancelQueries({ queryKey: key })
      qc.setQueryData<MenuView>(key, (v) => {
        if (!v) return v
        const others = v.items.filter((x) => !!x.mine !== mine)
        return {
          ...v,
          items: mine ? [...others, ...items] : [...items, ...others],
        }
      })
    },
    onError: failed,
  })
  const write = useMutation({
    mutationFn: (board: { name: string; icon: string }) =>
      dialog?.entry
        ? api.updateBoard(id!, dialog.entry.id, board, mine)
        : api.addBoard(id!, board, mine),
    onSuccess: async (item) => {
      const added = !dialog?.entry
      await again()
      setDialog(null)
      if (added) navigate(`/tableaux/${item.id}`)
    },
    onError: failed,
  })
  const remove = useMutation({
    mutationFn: (board: string) => api.deleteBoard(id!, board, mine),
    onSuccess: again,
    onError: failed,
  })

  const items = mine ? menu.mine : menu.items
  const onDragEnd = (e: DragEndEvent) => {
    if (e.over && e.active.id !== e.over.id)
      save.mutate(movedEntry(items, String(e.active.id), String(e.over.id)))
  }
  const list = (entries: MenuEntry[]) => (
    <DndContext
      sensors={sensors}
      collisionDetection={closestCenter}
      onDragEnd={onDragEnd}
    >
      <SortableContext
        items={entries.map((e) => e.id)}
        strategy={verticalListSortingStrategy}
      >
        <ul className="grid gap-2">
          {entries.map((entry) => (
            <Row
              key={entry.id}
              entry={entry}
              onShown={(shown) =>
                save.mutate(
                  items.map((x) =>
                    x.id === entry.id ? { ...x, hidden: !shown } : x
                  )
                )
              }
              onEdit={() => setDialog({ entry })}
              onDelete={() => remove.mutate(entry.id)}
            />
          ))}
        </ul>
      </SortableContext>
    </DndContext>
  )

  return {
    menu,
    list,
    add: (
      <Button variant="outline" size="sm" onClick={() => setDialog({})}>
        <Plus /> {t("Ajouter un tableau de bord")}
      </Button>
    ),
    dialog: dialog && (
      <BoardDialog
        board={dialog.entry?.board}
        busy={write.isPending}
        onClose={() => setDialog(null)}
        onDone={(board) => write.mutate(board)}
      />
    ),
  }
}

/** The menu of the installation chosen: its order, what it hides, the dashboards added to it. */
export function MenuSettings() {
  const { menu, list, add, dialog } = useMenuEditor(false)
  if (menu.loading) return <Skeleton className="h-96 rounded-3xl" />
  if (!menu.installation)
    return (
      <p className="text-sm text-muted-foreground">
        {t("Ajoutez d’abord une installation.")}
      </p>
    )
  if (!menu.canEdit)
    return (
      <p className="text-sm text-muted-foreground">
        {t(
          "Seuls ses administrateurs modifient le menu de cette installation."
        )}
      </p>
    )

  return (
    <>
      <Card>
        <CardHeader>
          <CardTitle>{t("Maison")}</CardTitle>
          <CardAction>{add}</CardAction>
        </CardHeader>
        <CardContent>{list(menu.all.home)}</CardContent>
      </Card>
      <Card>
        <CardHeader>
          <CardTitle>{t("Automatismes")}</CardTitle>
        </CardHeader>
        <CardContent>{list(menu.all.automations)}</CardContent>
      </Card>
      {dialog}
    </>
  )
}

/** The dashboards of the user's own, in the installation chosen. */
export function MyBoards() {
  const { menu, list, add, dialog } = useMenuEditor(true)
  if (menu.loading || !menu.installation) return null
  return (
    <Card className="rounded-3xl sm:max-w-lg">
      <CardHeader>
        <CardTitle>{t("Mes tableaux de bord")}</CardTitle>
        <CardDescription>
          {t("Dans {name}. Personne d’autre ne les voit.", {
            name: menu.installation.name,
          })}
        </CardDescription>
      </CardHeader>
      {menu.all.mine.length > 0 && (
        <CardContent>{list(menu.all.mine)}</CardContent>
      )}
      <CardFooter>{add}</CardFooter>
      {dialog}
    </Card>
  )
}
