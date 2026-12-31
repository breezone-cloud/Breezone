import { useEffect, useMemo, useState } from "react"
import { Navigate, useNavigate } from "react-router"
import { useMutation } from "@tanstack/react-query"
import { ArrowLeft, Loader2, RotateCw } from "lucide-react"
import { toast } from "sonner"
import { api } from "@/lib/api"
import { errorText, number } from "@/lib/format"
import {
  firstPlaces,
  neighbour,
  sameRooms,
  strandedBy,
  withImport,
  withModels,
  type Imported,
  type Place,
} from "@/lib/import-plan"
import {
  boxOf,
  levelBox,
  newId,
  round,
  turn,
  type HomePlan,
  type PlanBuilding,
  type Point,
} from "@/lib/home-plan"
import { t, tn } from "@/lib/i18n"
import {
  floorsByGroup,
  floorsByHeight,
  groundOf,
  guessRoles,
  guessScale,
  landBox,
  levelsOf,
  movedParts,
  settle,
  wallAngle,
  type Floor,
  type LevelParts,
  type Role,
} from "@/lib/model-import"
import { movedWindows, windowsOf } from "@/lib/model-openings"
import { changeDraft, type Draft } from "@/lib/plan-draft"
import { useOwnRooms } from "@/lib/selected-installation"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { HomeView } from "@/components/home3d/home-view"
import {
  fileOf,
  itemsOf,
  keepShown,
  pieceLook,
  renameModel,
  shownId,
  showModel,
  useModels,
} from "@/components/home3d/level-models"
import {
  openedModel,
  openModel,
  type OpenedModel,
} from "@/components/home3d/opened-model"
import {
  ChoiceRow,
  Choices,
  Field,
  MetresInput,
  Panel,
  PanelTitle,
  Turn,
} from "@/components/home3d/parts"
import { storedStyle, styleOf } from "@/components/home3d/styles"
import { useOpenDraft, useOwnDevices } from "@/components/home3d/use-home"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"
import { BrandLoader } from "@/components/brand"
import { Switch } from "@/components/ui/switch"
import { WORK } from "./home-3d"

const ROLES: { id: Role; label: string }[] = [
  { id: "floor", label: t("Étage") },
  { id: "roof", label: t("Toit") },
  { id: "furniture", label: t("Meubles") },
  { id: "rooms", label: t("Plafonds") },
  { id: "land", label: t("Extérieur") },
  { id: "ignore", label: t("Ignorer") },
]
const NEW = "new"

/** What a 3D file holds, sorted into the floors of a building. */
export function Home3dImportPage() {
  const { view, draft } = useOpenDraft()
  const [model] = useState(openedModel)
  if (!model || (view.data && (!view.data.can_edit || view.data.unreadable)))
    return <Navigate to="/maison-3d" replace />
  if (!draft)
    return (
      <BrandLoader label={t("Préparation du modèle…")} className="h-[60dvh]" />
    )
  return <Sorting model={model} draft={draft} />
}

const plain = (s: string) =>
  s
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .trim()

/** SketchUp writes the spaces of its names as underscores. */
const legible = (name: string) => name.replace(/[_\s]+/g, " ").trim()

const floorName = (rank: number) =>
  rank === 0
    ? t("Rez-de-chaussée")
    : rank === 1
      ? t("Étage")
      : rank > 1
        ? t("Étage {n}", { n: rank })
        : rank === -1
          ? t("Sous-sol")
          : t("Sous-sol {n}", { n: -rank })

/** The corner of the floor the others are lined up with, less the one found. */
function firstSpot(
  building: PlanBuilding | null,
  places: Place[],
  found: { rooms: { poly: Point[] }[] }[]
): Point {
  const near = neighbour(building, places)
  const box = near && levelBox(near)
  if (!box) return [0, 0]
  const at = places.findIndex((p) => p === near.id)
  const own = boxOf((found[at] ?? found[0])?.rooms.flatMap((r) => r.poly) ?? [])
  return own ? [round(box.x0 - own.x0), round(box.y0 - own.y0)] : [0, 0]
}

function Sorting({ model, draft }: { model: OpenedModel; draft: Draft }) {
  const navigate = useNavigate()
  const own = useOwnRooms()
  // Nothing drawn yet: the room that comes with a new plan gives its place.
  const plan = useMemo<HomePlan>(
    () =>
      draft.fresh && draft.plan === draft.start
        ? { ...draft.plan, buildings: [] }
        : draft.plan,
    [draft]
  )
  const [start] = useState(() => {
    const scale = guessScale(model.groups)
    const angle = wallAngle(model.groups)
    return { scale, angle }
  })
  const [scale, setScale] = useState(start.scale)
  const [rot, setRot] = useState(0)
  const [upright, setUpright] = useState(false)
  const groups = useMemo(
    () => settle(model.groups, { scale, rot: rot - start.angle, upright }),
    [model, scale, rot, start, upright]
  )
  const [roles, setRoles] = useState(() => guessRoles(groups))
  const [split, setSplit] = useState(() => {
    const drawn = floorsByGroup(groups, roles)
    return (
      drawn.length === 0 ||
      (drawn.length === 1 && floorsByHeight(groups, roles).length > 1)
    )
  })
  const [heights, setHeights] = useState<Floor[] | null>(null)
  const floors = useMemo(
    () =>
      split
        ? (heights ?? floorsByHeight(groups, roles))
        : floorsByGroup(groups, roles),
    [groups, roles, split, heights]
  )
  const found = useMemo(
    () => levelsOf(groups, roles, floors, split),
    [groups, roles, floors, split]
  )
  const windows = useMemo(
    () =>
      found.map((f) => [
        ...windowsOf(
          f.parts.shell,
          f.rooms.map((r, k) => ({ ...r, id: `${k}`, cover: "roof" }))
        ),
        ...f.gaps,
      ]),
    [found]
  )
  const ground = floors.length ? groundOf(floors) : 0

  const [into, setInto] = useState(
    plan.buildings.find((b) => b.id === model.to?.building)?.id ??
      plan.buildings[0]?.id ??
      NEW
  )
  const building = plan.buildings.find((b) => b.id === into) ?? null
  /** What was chosen by hand, floor by floor. */
  const [asked, setAsked] = useState<Record<number, Place>>({})
  const places = useMemo(() => {
    const wanted =
      building && building.id === model.to?.building
        ? model.to.place
        : undefined
    return firstPlaces(building, floors.length, ground, wanted).map(
      (p, i) => asked[i] ?? p
    )
  }, [building, floors.length, ground, model, asked])
  const [spot, setSpot] = useState<Point | null>(null)
  const auto = useMemo(
    () => firstSpot(building, places, found),
    [building, places, found]
  )
  const [x, y] = building ? (spot ?? auto) : [0, 0]
  const [left, setLeft] = useState<ReadonlySet<string>>(new Set())
  /** The place of the floor seen: its id changes with each setting. */
  const [view, setView] = useState<number | null>(null)
  const [top, setTop] = useState(false)
  const [openings, setOpenings] = useState(true)
  const [roofs, setRoofs] = useState(true)

  // ---------- The plan with the floors of the file ----------

  const read = useModels(plan)

  const shown = useMemo(() => {
    const taken = new Set(
      plan.buildings.flatMap((b) =>
        b.levels.flatMap((l) =>
          places.includes(l.id) ? [] : l.rooms.map((r) => r.room_id)
        )
      )
    )
    const parts: LevelParts[] = []
    const names: Record<string, string> = {}
    const levels = found.map((f, i): Imported["levels"][number] => {
      const under = floors[i - 1] as Floor | undefined
      const moved = movedParts(f.parts, x, y)
      parts.push(moved)
      const id = shownId()
      showModel(id, moved)
      const polys = f.rooms.map((r) =>
        r.poly.map(([a, b]): Point => [round(a + x), round(b + y)])
      )
      const before = sameRooms(
        building?.levels.find((l) => l.id === places[i])?.rooms ?? [],
        polys
      )
      const rooms = f.rooms.flatMap((r, k) => {
        const old = before[k]
        const name = r.name || old?.name || t("Pièce {n}", { n: k + 1 })
        names[`${i}:${k}`] = name
        if (left.has(`${i}:${k}`)) return []
        const same =
          own?.find((o) => plain(o.name) === plain(name) && !taken.has(o.id)) ??
          own?.find((o) => o.id === old?.room_id && !taken.has(o.id))
        if (same) taken.add(same.id)
        return [
          {
            id: newId("r"),
            name: same?.name ?? name,
            ...(same ? { room_id: same.id } : {}),
            poly: polys[k],
            cover: old?.cover ?? ("roof" as const),
            ...(old?.floor ? { floor: old.floor } : {}),
          },
        ]
      })
      return {
        place: places[i] ?? NEW,
        name: (floors.length === 1 && model.to?.name) || floorName(i - ground),
        h: f.h,
        slab: under
          ? Math.min(3, Math.max(0.05, round(floors[i].base - under.top)))
          : null,
        rooms,
        model: id,
        furnished: moved.pieces.length + moved.furniture.length > 0,
        items: itemsOf(moved),
        openings: movedWindows(windows[i], x, y, rooms),
      }
    })
    const from: Imported = {
      building: building?.id ?? null,
      name: t("Maison"),
      rot: turn(start.angle - rot),
      ground,
      levels,
      land: landBox(parts),
    }
    const next = withImport(plan, from, pieceLook)
    const home =
      next.buildings.find((b) =>
        b.levels.some((l) => levels.some((m) => m.model === l.model))
      ) ?? null
    return { from, parts, names, next, home }
    // `read`: the furniture replaced is known once its models are there.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [
    plan,
    read,
    found,
    windows,
    floors,
    places,
    x,
    y,
    left,
    own,
    building,
    ground,
    start,
    rot,
    model,
  ])
  const { home } = shown
  const devices = useOwnDevices().list
  const stranded = useMemo(
    () => strandedBy(plan, shown.next),
    [plan, shown.next]
  )
  const ids = shown.from.levels.map((l) => l.model)
  const kept = ids.join(" ")
  useEffect(() => keepShown(kept.split(" ")), [kept])
  const mine =
    home?.levels.filter((l) => l.model && ids.includes(l.model)) ?? []

  const leave = () => {
    openModel(null)
    navigate(
      draft.fresh && !draft.past.length ? "/maison-3d" : "/maison-3d/modifier"
    )
  }
  const save = useMutation({
    mutationFn: async () => {
      const { from, parts, next } = shown
      const sent = new Map<string, string>()
      for (const [i, l] of from.levels.entries()) {
        if (l.place === "none") continue
        const { id } = await api.sendHomeModel(await fileOf(parts[i]))
        sent.set(l.model, id)
      }
      for (const [shown, id] of sent) renameModel(shown, id)
      return withModels(next, sent)
    },
    onSuccess: (next) => {
      changeDraft(() => next)
      openModel(null)
      navigate("/maison-3d/modifier/etages")
      toast.success(t("Modèle importé. Enregistrez la maison pour le garder."))
    },
    onError: (e) => toast.error(errorText(e)),
  })

  // ---------- What is chosen ----------

  const span = boxOf(found.flatMap((f) => f.rooms.flatMap((r) => r.poly)))
  const wide = span ? span.x1 - span.x0 : 0
  const deep = span ? span.y1 - span.y0 : 0
  const size = span
    ? t("{w} × {d} m", { w: number(wide, 1), d: number(deep, 1) })
    : ""
  /** The file seen otherwise: what was set by hand from it goes. */
  const again = () => {
    setHeights(null)
    setSpot(null)
    setLeft(new Set())
  }
  const resize = (now: number, wanted: number) => {
    if (!now) return
    setScale(scale * (wanted / now))
    again()
  }
  const sort = (i: number, role: Role) => {
    const next = roles.map((r, k) => (k === i ? role : r))
    setRoles(next)
    setAsked({})
    again()
  }
  const setHeight = (i: number, change: Partial<Floor>) => {
    setHeights(floors.map((f, k) => (k === i ? { ...f, ...change } : f)))
    setLeft(new Set())
  }
  const single = floors.length === 1
  const placeOptions = (): { id: Place; label: string }[] => {
    const levels = building?.levels ?? []
    const over = [...levels].reverse()
    const replace = over.map((l) => ({
      id: l.id,
      label: single ? t("Remplacer « {name} »", { name: l.name }) : l.name,
    }))
    if (!single)
      return [
        ...replace,
        { id: NEW, label: t("Nouvel étage") },
        { id: "none", label: t("Ignorer") },
      ]
    if (!building) return [{ id: NEW, label: t("Nouvel étage") }]
    return [
      {
        id: `at:${levels.length}`,
        label: t("Au-dessus de « {name} »", { name: levels.at(-1)!.name }),
      },
      ...over.flatMap((l, k) => {
        const i = levels.length - 1 - k
        const under = levels[i - 1]
        return [
          replace[k],
          ...(under
            ? [
                {
                  id: `at:${i}`,
                  label: t("Entre « {under} » et « {over} »", {
                    under: under.name,
                    over: l.name,
                  }),
                },
              ]
            : []),
        ]
      }),
      {
        id: "at:0",
        label: t("En dessous de « {name} »", { name: levels[0].name }),
      },
    ]
  }
  const pick = (
    value: string,
    options: { id: string; label: string }[],
    label: string,
    onChange: (v: string) => void,
    className = "w-40"
  ) => (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger className={className} aria-label={label}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {options.map((o) => (
          <SelectItem key={o.id} value={o.id}>
            {o.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
  const place = (i: number, name: string, className?: string) =>
    pick(
      places[i] ?? NEW,
      placeOptions(),
      name,
      (v) => {
        setAsked({ ...asked, [i]: v })
        setSpot(null)
      },
      className
    )
  const titleOf = (i: number) =>
    shown.from.levels[i]?.name ?? floorName(i - ground)
  const kept3d = storedStyle()
  const style = styleOf(kept3d).still ? "real" : kept3d
  const seen = home && (home.levels[view ?? -1]?.id ?? home.id)
  const rooms = found.flatMap((f, i) =>
    f.rooms.map((_, k) => ({
      key: `${i}:${k}`,
      name: shown.names[`${i}:${k}`],
      floor: titleOf(i),
    }))
  )

  return (
    <>
      <PageHeader
        title={
          <span className="inline-flex items-center gap-2">
            <Button
              variant="ghost"
              size="icon"
              aria-label={t("Retour")}
              onClick={leave}
            >
              <ArrowLeft />
            </Button>
            {t("Importer un modèle 3D")}
          </span>
        }
        actions={
          <>
            <span className="max-w-72 truncate text-sm text-muted-foreground">
              {[model.file, size].filter(Boolean).join(" · ")}
            </span>
            <Button variant="outline" onClick={leave}>
              {t("Annuler")}
            </Button>
            <Button
              disabled={!mine.length || save.isPending}
              onClick={() => save.mutate()}
            >
              {save.isPending && <Loader2 className="animate-spin" />}
              {t("Importer")}
            </Button>
          </>
        }
      />
      <div className={cn(WORK, "lg:grid-cols-[minmax(0,1fr)_26rem]")}>
        {seen ? (
          <HomeView
            plan={shown.next}
            devices={[]}
            style={style}
            view={seen}
            night={false}
            top={top}
            together
            edit={top && building ? "models" : undefined}
            moving={mine.map((l) => l.id).join(" ")}
            openings={openings}
            onOpenings={setOpenings}
            roofs={roofs}
            onRoofs={setRoofs}
            events={{
              onModelsMoved: (dx, dy) =>
                setSpot([round(x + dx), round(y + dy)]),
            }}
            className="h-[60dvh] lg:h-auto"
          >
            <Choices
              floating
              vertical
              label={t("Étage")}
              value={seen === home.id ? "all" : seen}
              choices={[
                { id: "all", label: t("Tous les étages") },
                ...home.levels
                  .map((l) => ({ id: l.id, label: l.name }))
                  .reverse(),
              ]}
              onChange={(id) => {
                const i = home.levels.findIndex((l) => l.id === id)
                setView(i < 0 ? null : i)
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
        ) : (
          <p className="grid place-items-center rounded-3xl border border-dashed p-6 text-center text-sm text-muted-foreground">
            {t("Aucun étage trouvé. Choisissez les groupes qui en sont un.")}
          </p>
        )}
        <Panel>
          {plan.buildings.length > 0 && (
            <Field label={t("Bâtiment")}>
              {pick(
                into,
                [
                  ...plan.buildings.map((b) => ({ id: b.id, label: b.name })),
                  { id: NEW, label: t("Nouveau bâtiment") },
                ],
                t("Bâtiment"),
                (v) => {
                  setInto(v)
                  setAsked({})
                  setSpot(null)
                  setView(null)
                },
                "w-full"
              )}
            </Field>
          )}
          <PanelTitle>
            {tn(floors.length, "{n} étage trouvé", "{n} étages trouvés")}
          </PanelTitle>
          <Choices
            label={t("Étages")}
            value={split ? "heights" : "groups"}
            choices={[
              { id: "groups", label: t("Par groupes") },
              { id: "heights", label: t("Par hauteur") },
            ]}
            onChange={(v) => {
              setSplit(v === "heights")
              setAsked({})
              again()
            }}
          />
          {[...floors.keys()].reverse().map((i) => {
            const f = floors[i]
            return (
              <div key={i} className="grid grid-cols-1 gap-2">
                <ChoiceRow
                  title={
                    split
                      ? titleOf(i)
                      : f.groups
                          .map((g) => legible(groups[g].name))
                          .join(", ") || titleOf(i)
                  }
                  detail={t("Sol à {n} m", { n: number(f.base, 2) })}
                  end={!single && place(i, titleOf(i))}
                />
                {split && (
                  <div className="grid grid-cols-2 gap-2">
                    <Field label={t("Sol (m)")}>
                      <MetresInput
                        value={f.base}
                        min={(floors[i - 1]?.base ?? -101.5) + 1.5}
                        max={f.top - 1}
                        onChange={(base) => setHeight(i, { base })}
                      />
                    </Field>
                    <Field label={t("Plafond (m)")}>
                      <MetresInput
                        value={f.top}
                        min={f.base + 1}
                        max={floors[i + 1]?.base ?? f.base + 20}
                        onChange={(top) => setHeight(i, { top })}
                      />
                    </Field>
                  </div>
                )}
              </div>
            )
          })}
          {single && building && (
            <Field label={t("Position")}>
              {place(0, t("Position"), "w-full")}
            </Field>
          )}

          <PanelTitle>{t("Taille et position")}</PanelTitle>
          <div className="grid grid-cols-2 gap-2">
            <Field label={t("Largeur (m)")}>
              <MetresInput
                value={wide}
                min={1}
                max={200}
                onChange={(v) => resize(wide, v)}
              />
            </Field>
            <Field label={t("Profondeur (m)")}>
              <MetresInput
                value={deep}
                min={1}
                max={200}
                onChange={(v) => resize(deep, v)}
              />
            </Field>
            {building && (
              <>
                <Field label={t("Vers la droite (m)")}>
                  <MetresInput
                    value={x}
                    min={-200}
                    max={200}
                    onChange={(v) => setSpot([v, y])}
                  />
                </Field>
                <Field label={t("Vers l’avant (m)")}>
                  <MetresInput
                    value={y}
                    min={-200}
                    max={200}
                    onChange={(v) => setSpot([x, v])}
                  />
                </Field>
              </>
            )}
          </div>
          {building && (
            <p className="text-xs text-muted-foreground">
              {t("En vue de dessus, le modèle se déplace aussi à la souris.")}
            </p>
          )}
          <Turn
            label={t("Orientation")}
            value={rot}
            step={90}
            onChange={(v) => {
              setRot(v)
              again()
            }}
          />
          <Button
            variant="outline"
            onClick={() => {
              setUpright(!upright)
              setAsked({})
              again()
            }}
          >
            <RotateCw /> {t("Redresser un modèle couché")}
          </Button>

          {read && stranded.length > 0 && (
            <>
              <PanelTitle
                end={<Badge variant="secondary">{stranded.length}</Badge>}
              >
                {t("Modules à replacer")}
              </PanelTitle>
              {stranded.map(({ device_id, why }) => (
                <ChoiceRow
                  key={device_id}
                  title={
                    devices.find((d) => d.id === device_id)?.name ??
                    t("Module indisponible")
                  }
                  detail={
                    why === "furniture"
                      ? t("Son meuble n’est pas dans ce fichier")
                      : t("Hors de la maison")
                  }
                />
              ))}
            </>
          )}

          <PanelTitle>{t("Groupes du fichier")}</PanelTitle>
          {groups.map((g, i) => (
            <ChoiceRow
              key={i}
              title={legible(g.name) || t("Sans nom")}
              end={pick(
                roles[i],
                ROLES,
                t("Rôle de {name}", { name: legible(g.name) || t("Sans nom") }),
                (v) => sort(i, v as Role)
              )}
            />
          ))}

          <PanelTitle
            end={<Badge variant="secondary">{rooms.length - left.size}</Badge>}
          >
            {t("Pièces trouvées")}
          </PanelTitle>
          {rooms.map((r) => (
            <ChoiceRow
              key={r.key}
              title={r.name}
              detail={r.floor}
              end={
                <Switch
                  checked={!left.has(r.key)}
                  aria-label={r.name}
                  onCheckedChange={(on) => {
                    const next = new Set(left)
                    if (on) next.delete(r.key)
                    else next.add(r.key)
                    setLeft(next)
                  }}
                />
              }
            />
          ))}
        </Panel>
      </div>
    </>
  )
}
