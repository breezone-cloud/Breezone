import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react"
import {
  ArrowLeftRight,
  ArrowUpDown,
  DoorOpen,
  Eraser,
  Eye,
  EyeOff,
  FoldVertical,
  Grid2x2,
  Minus,
  MousePointer2,
  MoveHorizontal,
  MoveVertical,
  Plus,
  RotateCcw,
  Scissors,
  SquareDashed,
  SquareSplitHorizontal,
  Trash2,
  type LucideIcon,
} from "lucide-react"
import { toast } from "sonner"
import { number } from "@/lib/format"
import {
  area,
  boxOf,
  cutPlace,
  cutRooms,
  facesRange,
  fillingsOf,
  gapsAlong,
  heldOpenings,
  inside,
  joinFaces,
  middle,
  moveFaces,
  newId,
  normalize,
  openingMiddle,
  openingSpot,
  round,
  setGaps,
  slantedWalls,
  wallFaces,
  wallsOf,
  withoutFaces,
  withoutWall,
  type Cut,
  type PlanLevel,
  type PlanOpening,
  type PlanRoom,
  type Point,
  type Wall,
  type Filling,
} from "@/lib/home-plan"
import { t } from "@/lib/i18n"
import { windowAt } from "@/lib/model-openings"
import { erasedWith } from "@/lib/model-walls"
import {
  endOf,
  named,
  parted,
  pathTo,
  reachOf,
  traced,
  type Path,
} from "@/lib/wall-path"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import { Switch } from "@/components/ui/switch"
import {
  ChoiceRow,
  Field,
  FLOATING,
  Grid,
  MetresInput,
  Panel,
  PanelTitle,
} from "./parts"

type Tool =
  "edit" | "room" | "wall" | "share" | "cut" | "door" | "window" | "erase"

type Rubbed = [number, number, number, number]

const TOOLS: { id: Tool; label: string; icon: LucideIcon; help: string }[] = [
  {
    id: "edit",
    label: t("Modifier"),
    icon: MousePointer2,
    help: t(
      "Glissez un mur, un point de séparation, une porte ou une fenêtre pour les déplacer."
    ),
  },
  {
    id: "room",
    label: t("Pièce"),
    icon: SquareDashed,
    help: t("Cliquez chaque angle, puis revenez au premier point."),
  },
  {
    id: "wall",
    label: t("Mur"),
    icon: Plus,
    help: t(
      "Cliquez où le mur commence, puis où il finit. Il s’arrête au premier mur ; pour l’arrêter avant, cliquez deux fois au même endroit."
    ),
  },
  {
    id: "share",
    label: t("Diviser"),
    icon: SquareSplitHorizontal,
    help: t(
      "Cliquez sur un mur, puis sur celui à rejoindre : la pièce est divisée sans mur. Un clic entre les deux fait un angle."
    ),
  },
  {
    id: "cut",
    label: t("Séparer"),
    icon: Scissors,
    help: t(
      "Cliquez sur un mur : chaque partie se déplace ensuite seule. Glissez un point pour le déplacer, cliquez dessus pour l’enlever."
    ),
  },
  {
    id: "door",
    label: t("Porte"),
    icon: DoorOpen,
    help: t("Cliquez sur un mur pour poser une porte."),
  },
  {
    id: "window",
    label: t("Fenêtre"),
    icon: Grid2x2,
    help: t("Cliquez sur un mur pour poser une fenêtre."),
  },
  {
    id: "erase",
    label: t("Gomme"),
    icon: Eraser,
    help: t("Tracez un rectangle sur un mur du plan importé pour l’effacer."),
  },
]

type Chosen =
  | { kind: "room"; id: string }
  | { kind: "opening"; id: string }
  /** By where it is: a wall is made again at each change. */
  | { kind: "wall"; ax: 0 | 1; c: number; at: number }
  | { kind: "cut"; k: Cut }
  | null

type Ghost =
  /** `glass`: a window its model already has. */
  | { kind: "opening"; o: PlanOpening; glass?: boolean }
  | { kind: "cut"; w: Wall; at: number }
  | null

type Drag =
  | {
      kind: "wall"
      w: Wall
      /** With those of the same wall in an imported floor. */
      faces: Wall[]
      rooms: PlanRoom[]
      openings: PlanOpening[]
      cuts: Cut[]
      off: number
      /** Where it was taken hold of, along it. */
      at: number
      /** How far it may go, from where it is. */
      range: [number, number]
    }
  | { kind: "opening"; o: PlanOpening; off: Point }
  | {
      kind: "cut"
      k: Cut
      cuts: Cut[]
      /** The wall as it is without this cut. */
      whole: Wall
      from: number
      moved: boolean
    }

const rubbedFrom = (p: Point, q: Point): Rubbed => [
  round(Math.min(p[0], q[0])),
  round(Math.min(p[1], q[1])),
  round(Math.max(p[0], q[0])),
  round(Math.max(p[1], q[1])),
]

const rubOutline = ([x, y]: Point, [u, v]: Point) =>
  `${x},${y} ${u},${y} ${u},${v} ${x},${v}`

type Preview = { rooms: PlanRoom[]; openings: PlanOpening[]; cuts: Cut[] }

const ends = (w: { ax: 0 | 1; c: number; a: number; b: number }) =>
  w.ax
    ? { x1: w.c, y1: w.a, x2: w.c, y2: w.b }
    : { x1: w.a, y1: w.c, x2: w.b, y2: w.c }

/** Without transparency: the walls overlap at the corners. */
const WALL = "color-mix(in oklab, var(--foreground) 72%, var(--card))"

const NO_CUTS: Cut[] = []
const NO_GLASS: PlanOpening[] = []

const EYE = cn(FLOATING, "hover:bg-[oklch(0.25_0.03_262)]")

/** How near one may look, and what a press of a button does. */
const [NEAREST, NEARER] = [8, 1.5]

type Look = { zoom: number; x: number; y: number }

const cutPoint = (k: Cut): Point => (k.ax ? [k.c, k.at] : [k.at, k.c])

function Opening({
  o,
  through,
  color,
  ghost = false,
}: {
  o: PlanOpening
  /** The thick wall it goes through. */
  through?: Filling
  color: string
  ghost?: boolean
}) {
  const side = o.flip ? 1 : -1
  const h = o.hinge ? o.w : 0
  const window = o.kind === "window"
  const place =
    o.axis === "y"
      ? `matrix(0 1 1 0 ${o.at} ${o.from})`
      : `matrix(1 0 0 1 ${o.from} ${o.at})`
  return (
    <g
      transform={place}
      fill="none"
      stroke={color}
      pointerEvents="none"
      opacity={ghost ? 0.8 : 1}
    >
      <path d={`M0 0H${o.w}`} stroke="var(--card)" strokeWidth={0.2} />
      {through && (
        <rect
          y={through.c0 - o.at - 0.06}
          width={o.w}
          height={through.c1 - through.c0 + 0.12}
          fill="var(--card)"
          stroke="none"
        />
      )}
      {window && (
        <path
          d={`M0 -.05H${o.w}M0 .05H${o.w}M0 -.1V.1M${o.w} -.1V.1`}
          strokeWidth={0.05}
        />
      )}
      {o.kind === "door" && o.slide && (
        <>
          <path d={`M0 0H${o.w}M0 -.1V.1M${o.w} -.1V.1`} strokeWidth={0.04} />
          <path d={`M${h} 0H${o.w / 2}`} strokeWidth={0.12} />
        </>
      )}
      {o.kind === "door" && !o.slide && (
        <>
          <path
            d={`M${o.w - h} 0A${o.w} ${o.w} 0 0 ${!!o.hinge !== !!o.flip ? 1 : 0} ${h} ${side * o.w}`}
            strokeWidth={0.04}
          />
          <path d={`M${h} 0V${side * o.w}`} strokeWidth={0.09} />
        </>
      )}
      {o.kind === "gate" && (
        <path
          d={`M0 -.1V.1M${o.w} -.1V.1M0 0H${o.w}`}
          strokeWidth={0.06}
          strokeDasharray=".2 .1"
        />
      )}
    </g>
  )
}

/** The rooms of a floor seen from above: traced, their walls and openings moved. */
export function RoomsEditor({
  level,
  under,
  behind,
  around,
  nameOf,
  cuts = NO_CUTS,
  glass = NO_GLASS,
  onGlass,
  erased,
  onErased,
  onChange,
  roomSettings,
  actions,
  children,
}: {
  level: PlanLevel
  /** The next floor to draw over, faint. */
  under: PlanLevel | undefined
  /** What the rooms are drawn over: the floor seen from above. */
  behind?: ReactNode
  /** The corners of what is behind, to have it in sight. */
  around?: Point[]
  nameOf: (r: PlanRoom) => string
  /** Where its walls are cut. */
  cuts?: Cut[]
  /** The windows of its imported model that the plan does not know. */
  glass?: PlanOpening[]
  onGlass?: (o: PlanOpening) => void
  /** What was rubbed out of its imported model; none without a model. */
  erased?: Rubbed[]
  onErased?: (erased: Rubbed[]) => void
  onChange: (change: Partial<PlanLevel> | null, cuts?: Cut[]) => void
  roomSettings: (r: PlanRoom) => ReactNode
  /** Over the list of the rooms. */
  actions?: ReactNode
  /** Over the drawing. */
  children?: ReactNode
}) {
  const [tool, setTool] = useState<Tool>(
    // Nothing but an image to trace over.
    level.image && !level.rooms.length ? "room" : "edit"
  )
  const [chosen, setChosen] = useState<Chosen>(null)
  const setCuts = (to: Cut[]) => onChange(null, to)
  const [points, setPoints] = useState<Point[]>([])
  const [next, setNext] = useState<Point | null>(null)
  /** The wall being traced: where it was begun, then its corners; where it would go. */
  const [path, setPath] = useState<Point | Path | null>(null)
  const [ahead, setAhead] = useState<Path | null>(null)
  /** Where the button went down to begin it: it may be dragged too. */
  const begun = useRef<Point | null>(null)
  const [ghost, setGhost] = useState<Ghost>(null)
  const [preview, setPreview] = useState<Preview | null>(null)
  const [openings, setOpenings] = useState(true)
  const [backdrop, setBackdrop] = useState(true)
  const drag = useRef<Drag | null>(null)
  /** The rectangle being rubbed out: where it started, where it is. */
  const [rub, setRub] = useState<[Point, Point] | null>(null)
  const svg = useRef<SVGSVGElement>(null)
  /** How near the drawing is seen, and the point in the middle. */
  const [look, setLook] = useState<Look | null>(null)
  /** Where the drawing was taken hold of, to move it. */
  const pan = useRef<{ x: number; y: number; from: Look } | null>(null)

  const kept = preview?.cuts ?? cuts
  const list = preview?.openings ?? level.openings
  const source = preview?.rooms ?? level.rooms
  const rooms = useMemo(() => cutRooms(source, kept), [source, kept])
  const walls = useMemo(() => wallsOf(rooms, kept), [rooms, kept])
  const shownCuts = kept.filter((k) =>
    walls.some((w) => w.ax === k.ax && w.c === k.c && w.a === k.at)
  )
  const indoor = rooms.filter((r) => !r.out)
  const fitted = list.filter((o) => o.kind !== "gap")
  const fillings = useMemo(
    () => fillingsOf(rooms, walls, list),
    [rooms, walls, list]
  )
  const throughOf = (o: PlanOpening) => {
    const m = o.from + o.w / 2
    return fillings.find(
      (f) =>
        (f.ax ? "y" : "x") === o.axis &&
        o.at >= f.c0 - 0.001 &&
        o.at <= f.c1 + 0.001 &&
        m > f.a &&
        m < f.b
    )
  }

  // What is drawn, not what is being dragged: the drawing stays still under the pointer.
  const frame = useMemo(() => {
    const box = boxOf(
      [...level.rooms, ...(under?.rooms ?? [])]
        .flatMap((r) => r.poly)
        .concat(around ?? [])
    ) ?? { x0: 0, y0: 0, x1: 12, y1: 9 }
    const x = Math.floor(box.x0 - 1.5)
    const y = Math.floor(box.y0 - 1.5)
    return {
      x,
      y,
      w: Math.ceil(box.x1 + 1.5) - x,
      h: Math.ceil(box.y1 + 1.5) - y,
    }
  }, [level.rooms, under, around])

  const zoom = look?.zoom ?? 1
  const seen = {
    w: frame.w / zoom,
    h: frame.h / zoom,
    x: look ? look.x - frame.w / zoom / 2 : frame.x,
    y: look ? look.y - frame.h / zoom / 2 : frame.y,
  }
  const lookAt = (to: Look) => {
    if (to.zoom <= 1.001) return setLook(null)
    const z = Math.min(NEAREST, to.zoom)
    const within = (v: number, from: number, size: number) =>
      Math.max(from + size / z / 2, Math.min(from + size - size / z / 2, v))
    setLook({
      zoom: z,
      x: within(to.x, frame.x, frame.w),
      y: within(to.y, frame.y, frame.h),
    })
  }
  const centre: Look = {
    zoom,
    x: seen.x + seen.w / 2,
    y: seen.y + seen.h / 2,
  }
  /** Nearer or farther, this point staying where it is. */
  const zoomBy = (k: number, [x, y]: Point = [centre.x, centre.y]) => {
    const to = Math.max(1, Math.min(NEAREST, zoom * k))
    const s = zoom / to
    lookAt({
      zoom: to,
      x: x + (centre.x - x) * s,
      y: y + (centre.y - y) * s,
    })
  }

  const wall =
    chosen?.kind === "wall"
      ? walls.find(
          (w) =>
            w.ax === chosen.ax &&
            w.c === chosen.c &&
            w.a <= chosen.at &&
            w.b >= chosen.at
        )
      : undefined
  const facesOf = (w: Wall) => (level.model ? wallFaces(rooms, walls, w) : [w])
  const faces = wall ? facesOf(wall) : []
  /** This cut, and the same one on the other face of an imported wall. */
  const twins = (k: Cut) =>
    level.model
      ? shownCuts.filter(
          (x) => x.ax === k.ax && x.at === k.at && Math.abs(x.c - k.c) <= 0.6
        )
      : [k]
  const room =
    chosen?.kind === "room"
      ? level.rooms.find((r) => r.id === chosen.id)
      : undefined
  const cut =
    chosen?.kind === "cut" ? shownCuts.find((k) => k === chosen.k) : undefined
  const opening =
    chosen?.kind === "opening"
      ? list.find((o) => o.id === chosen.id)
      : undefined

  const pick = (to: Tool) => {
    setTool(to)
    setChosen(null)
    setPoints([])
    setNext(null)
    setPath(null)
    setAhead(null)
    setGhost(null)
    setRub(null)
    if (to === "erase") setBackdrop(true)
    if (to === "door" || to === "window") setOpenings(true)
  }

  /** The rooms changed: the openings left without a wall go. */
  const commit = (
    to: PlanRoom[],
    doors: PlanOpening[] = level.openings,
    left?: Cut[]
  ) => {
    const clean = normalize(to)
    const inner = clean.filter((r) => !r.out)
    onChange(
      {
        rooms: clean,
        openings: heldOpenings(inner, doors),
      },
      left
    )
  }
  const setOpening = (o: PlanOpening) =>
    onChange({ openings: level.openings.map((x) => (x.id === o.id ? o : x)) })

  /** Its two faces as one line. */
  const thin =
    wall &&
    joinFaces(
      { rooms, openings: level.openings, cuts: shownCuts },
      wallFaces(rooms, walls, wall)
    )
  const thinned = () => {
    if (!wall || !thin || chosen?.kind !== "wall") return
    commit(thin.rooms, thin.openings, thin.cuts)
    setChosen({ kind: "wall", ax: wall.ax, c: thin.c, at: chosen.at })
  }

  const joinedBy = () => {
    if (!wall || chosen?.kind !== "wall") return null
    const one = withoutWall(level.rooms, wall, chosen.at)
    return one === "outer" && level.model
      ? withoutFaces(rooms, wall, walls, chosen.at)
      : one
  }
  const joined = joinedBy()
  /** Nothing is built along it. */
  const bare =
    !!wall && gapsAlong(level.openings, wall).every((part) => part.gap)
  /** On a terrace there is nothing to take away. */
  const built = !!wall && wall.rooms.some((r) => !r.out)
  const setBare = (gone: boolean) => {
    if (!wall) return
    // The other face of an imported wall, as far as this one goes.
    const parts = faces.map((w) => ({
      ax: w.ax,
      c: w.c,
      a: Math.max(w.a, wall.a),
      b: Math.min(w.b, wall.b),
    }))
    onChange({ openings: setGaps(level.openings, parts, gone) })
  }

  const removeChosen = () => {
    if (room) commit(level.rooms.filter((r) => r.id !== room.id))
    else if (opening)
      onChange({ openings: level.openings.filter((o) => o.id !== opening.id) })
    else if (cut) {
      const gone = twins(cut)
      setCuts(shownCuts.filter((k) => !gone.includes(k)))
    } else if (joined && typeof joined === "object") {
      const { keep, gone, poly } = joined
      commit(
        level.rooms
          .filter((r) => r.id === keep.id || r.id !== gone.id)
          .map((r) => (r.id === keep.id ? { ...r, poly } : r))
      )
      return setChosen({ kind: "room", id: keep.id })
    } else if (built && !bare) return setBare(true)
    else return
    setChosen(null)
  }

  const cutAt = (w: Wall, at: number) => {
    setCuts([
      ...shownCuts,
      ...facesOf(w)
        .filter((x) => x === w || (x.a < at - 0.05 && x.b > at + 0.05))
        .map((x) => ({ ax: x.ax, c: x.c, at })),
    ])
    setTool("edit")
    setGhost(null)
    setChosen({ kind: "wall", ax: w.ax, c: w.c, at: (at + w.b) / 2 })
  }

  // ---------- The pointer ----------

  const at = (e: { clientX: number; clientY: number }): Point => {
    const m = svg.current!.getScreenCTM()!.inverse()
    const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m)
    return [p.x, p.y]
  }

  /** On a corner already there, or every 10 cm; straight after the last point. */
  const snap = (p: Point): Point => {
    const corners = [...level.rooms, ...(under?.rooms ?? [])].flatMap(
      (r) => r.poly
    )
    const last = points.at(-1)
    return [0, 1].map((i) => {
      if (last && Math.abs(p[i] - last[i]) < 0.3) return last[i]
      const near = corners
        .map((c) => c[i])
        .find((v) => Math.abs(v - p[i]) < 0.2)
      return near ?? round(p[i], 0.1)
    }) as Point
  }

  const findGhost = (p: Point): Ghost => {
    const own = tool === "window" && windowAt(glass, p)
    if (own) return { kind: "opening", o: own, glass: true }
    if (tool === "door" || tool === "window") {
      const spot = openingSpot(
        indoor,
        level.openings,
        p,
        tool === "window" ? 1.2 : 0.9
      )
      if (!spot) return null
      const [x, y] = openingMiddle(spot)
      const beyond: Point = spot.axis === "x" ? [x, y + 0.05] : [x + 0.05, y]
      const before: Point = spot.axis === "x" ? [x, y - 0.05] : [x - 0.05, y]
      const has = (q: Point) => indoor.some((r) => inside(r.poly, q))
      return {
        kind: "opening",
        o: {
          id: "new",
          kind: tool,
          ...spot,
          // A door of the outside opens towards the inside.
          ...(tool === "door" && has(beyond) && !has(before) && { flip: true }),
        },
      }
    }
    if (tool === "cut") {
      let best: { ghost: Ghost; d: number } | null = null
      for (const w of walls) {
        const d = Math.abs(p[1 - w.ax] - w.c)
        const place = d < 0.3 ? cutPlace(w, p[w.ax]) : null
        if (place !== null && (!best || d < best.d))
          best = { ghost: { kind: "cut", w, at: place }, d }
      }
      return best?.ghost ?? null
    }
    return null
  }

  const place = (g: Ghost) => {
    if (g?.kind === "opening") {
      const o = g.glass ? g.o : { ...g.o, id: newId("o") }
      if (g.glass) onGlass?.(o)
      else onChange({ openings: [...level.openings, o] })
      setChosen({ kind: "opening", id: o.id })
    } else if (g?.kind === "cut") return cutAt(g.w, g.at)
    else return
    setGhost(null)
    setTool("edit")
  }

  /** Indoors first: a room may stand on a terrace. */
  const drawable = [...indoor, ...rooms.filter((r) => r.out)]

  const finish = (made: Path) => {
    setPath(null)
    setAhead(null)
    const wall = tool === "wall"
    if (!wall && !(made.from && made.to))
      return void toast.error(
        t("La limite doit aller d’un mur à un autre mur de la pièce.")
      )
    const polys = traced(made)
    if (polys === "free")
      return void toast.error(
        t("Le mur doit toucher un autre mur, au début ou à la fin.")
      )
    if (polys === "tight")
      return void toast.error(
        t("Le mur ne peut pas partir d’ici. Commencez un peu plus loin.")
      )
    const old = level.rooms.find((r) => r.id === made.room.id)!
    const parts = named(old, polys, t("Nouvelle pièce"))
    const to = level.rooms.flatMap((r) => (r === old ? parts : [r]))
    const lines = made.points.slice(1).map((q, i) => {
      const p = made.points[i]
      const ax: 0 | 1 = p[1] === q[1] ? 0 : 1
      return {
        ax,
        c: p[1 - ax],
        a: Math.min(p[ax], q[ax]),
        b: Math.max(p[ax], q[ax]),
      }
    })
    commit(to, wall ? undefined : setGaps(level.openings, lines, true))
    setTool("edit")
    setChosen({ kind: "room", id: (parts[1] ?? parts[0]).id })
  }

  /** One more place of the wall being traced. */
  const trail = (p: Point) => {
    const last = path && ("points" in path ? path.points.at(-1)! : path)
    if (!path || !last) return setPath(p)
    if (Math.hypot(p[0] - last[0], p[1] - last[1]) < 0.2) {
      // Twice at the same place: it stops there.
      if ("points" in path) finish(path)
      return
    }
    const to = pathTo(drawable, path, p)
    if (!to) return
    setAhead(null)
    if (to.to) finish(to)
    else setPath(to)
  }

  const trace = (p: Point) => {
    const q = snap(p)
    const [first] = points
    const closes =
      points.length > 2 && Math.hypot(p[0] - first[0], p[1] - first[1]) < 0.4
    if (!closes) {
      const last = points.at(-1)
      if (!last || last[0] !== q[0] || last[1] !== q[1])
        setPoints([...points, q])
      setNext(null)
      return
    }
    const id = newId("r")
    if (area(points) > 0.2) {
      commit([
        ...level.rooms,
        { id, name: t("Nouvelle pièce"), poly: points, cover: "roof" },
      ])
      setChosen({ kind: "room", id })
    }
    setPoints([])
    setNext(null)
    setTool("edit")
  }

  const onDown = (e: ReactPointerEvent) => {
    if (e.button || !e.isPrimary) return
    const p = at(e)
    if (tool === "room") return trace(p)
    if (tool === "wall" || tool === "share") {
      begun.current = path ? null : p
      trail(p)
      e.currentTarget.setPointerCapture(e.pointerId)
      return
    }
    if (tool === "erase") {
      setRub([p, p])
      e.currentTarget.setPointerCapture(e.pointerId)
      return
    }
    const {
      wall: wallKey,
      opening: id,
      cut: cutKey,
    } = (e.target as SVGElement).dataset
    if (cutKey) {
      const k = shownCuts[Number(cutKey)]
      const others = shownCuts.filter((x) => x !== k)
      const whole = wallsOf(cutRooms(level.rooms, others), others).find(
        (w) => w.ax === k.ax && w.c === k.c && w.a < k.at && w.b > k.at
      )
      if (!whole) return
      drag.current = {
        kind: "cut",
        k,
        cuts: shownCuts,
        whole,
        from: p[k.ax],
        moved: false,
      }
      setChosen({ kind: "cut", k })
      setGhost(null)
      e.currentTarget.setPointerCapture(e.pointerId)
      return
    }
    if (tool !== "edit") return place(findGhost(p))
    if (id) {
      const o = level.openings.find((x) => x.id === id)
      if (!o) return
      const m = openingMiddle(o)
      drag.current = { kind: "opening", o, off: [m[0] - p[0], m[1] - p[1]] }
      setChosen({ kind: "opening", id })
    } else if (wallKey) {
      const w = walls[Number(wallKey)]
      const held = Math.max(w.a, Math.min(w.b, p[w.ax]))
      const own = facesOf(w)
      const range = facesRange(own)
      // The end of a wall may go as far as the wall across, and close the room.
      const way = own.length === 1 ? endOf(rooms, w) : null
      const reach = way && reachOf(w, way)
      if (way && reach) range[way > 0 ? 1 : 0] = way * reach
      drag.current = {
        kind: "wall",
        w,
        faces: own,
        rooms,
        openings: level.openings,
        cuts: shownCuts,
        off: w.c - p[1 - w.ax],
        at: held,
        range,
      }
      setChosen({ kind: "wall", ax: w.ax, c: w.c, at: held })
    } else {
      const r =
        indoor.find((x) => inside(x.poly, p)) ??
        rooms.find((x) => inside(x.poly, p))
      setChosen(r ? { kind: "room", id: r.id } : null)
      if (!look) return
      pan.current = { x: e.clientX, y: e.clientY, from: centre }
    }
    e.currentTarget.setPointerCapture(e.pointerId)
  }

  const onMove = (e: ReactPointerEvent) => {
    if (pan.current) {
      const { x, y, from } = pan.current
      const { a } = svg.current!.getScreenCTM()!
      return lookAt({
        zoom,
        x: from.x - (e.clientX - x) / a,
        y: from.y - (e.clientY - y) / a,
      })
    }
    const p = at(e)
    if (rub) return setRub([rub[0], p])
    const d = drag.current
    if (d?.kind === "opening") {
      const spot = openingSpot(
        indoor,
        level.openings,
        [p[0] + d.off[0], p[1] + d.off[1]],
        d.o.w,
        d.o,
        1
      )
      if (spot)
        setPreview({
          rooms: level.rooms,
          cuts,
          openings: level.openings.map((o) =>
            o.id === d.o.id
              ? {
                  ...o,
                  ...spot,
                  // Measured in the wall it leaves.
                  ...(spot.at !== o.at && { off: undefined }),
                }
              : o
          ),
        })
      return
    }
    if (d?.kind === "cut") {
      const { k, whole } = d
      if (Math.abs(p[k.ax] - d.from) > 0.1) d.moved = true
      const to = d.moved
        ? cutPlace(
            whole,
            Math.max(whole.a + 0.3, Math.min(whole.b - 0.3, p[k.ax]))
          )
        : null
      if (to !== null) {
        const moved = { ...k, at: to }
        const pair = twins(k)
        setChosen({ kind: "cut", k: moved })
        setPreview({
          rooms: level.rooms,
          openings: level.openings,
          cuts: d.cuts.map((x) =>
            x === k ? moved : pair.includes(x) ? { ...x, at: to } : x
          ),
        })
      }
      return
    }
    if (d) {
      const { w, range } = d
      const v = p[1 - w.ax] + d.off
      const near = wallsOf(d.rooms)
        .filter(
          (x) => x.ax === w.ax && !d.faces.some((f) => f !== w && f.c === x.c)
        )
        .map((x) => x.c)
        .find((c) => Math.abs(c - v) < 0.15)
      const c = round(
        w.c +
          Math.max(range[0], Math.min(range[1], (near ?? round(v, 0.1)) - w.c))
      )
      setChosen({ kind: "wall", ax: w.ax, c, at: d.at })
      if (c === w.c) return setPreview(null)
      setPreview(moveFaces(d, d.faces, round(c - w.c)))
      return
    }
    if (tool === "room") setNext(points.length ? snap(p) : null)
    else if (tool === "wall" || tool === "share")
      setAhead(path && pathTo(drawable, path, p))
    else if (tool !== "edit") setGhost(findGhost(p))
  }

  const onUp = (e: ReactPointerEvent) => {
    const from = begun.current
    begun.current = null
    if (from) {
      const p = at(e)
      if (Math.hypot(p[0] - from[0], p[1] - from[1]) > 0.3) trail(p)
      return
    }
    if (pan.current) {
      pan.current = null
      return
    }
    if (rub) {
      const box = rubbedFrom(...rub)
      setRub(null)
      if (box[2] - box[0] > 0.04 && box[3] - box[1] > 0.04) {
        const all = erasedWith(erased ?? [], box)
        if (all) onErased?.(all)
        else
          toast.error(
            t(
              "Le nombre maximal de parties effacées est atteint sur cet étage."
            )
          )
      }
      return
    }
    const d = drag.current
    drag.current = null
    if (d?.kind === "cut") {
      if (preview) setCuts(preview.cuts)
      // A click, not a move.
      else if (tool === "cut" && !d.moved) {
        const gone = twins(d.k)
        setCuts(d.cuts.filter((x) => !gone.includes(x)))
        setChosen(null)
      }
      setPreview(null)
      return
    }
    if (!d || !preview) return
    if (d.kind === "opening") onChange({ openings: preview.openings })
    else
      commit(
        parted(preview.rooms, t("Nouvelle pièce")),
        preview.openings,
        preview.cuts
      )
    setPreview(null)
  }

  const onCancel = () => {
    drag.current = null
    pan.current = null
    begun.current = null
    setPreview(null)
    setRub(null)
  }

  const keys = useRef<(e: KeyboardEvent) => void>(() => {})
  useEffect(() => {
    keys.current = (e) => {
      const el = e.target as HTMLElement
      if (el.closest("input, textarea, select, [role=dialog], [role=listbox]"))
        return
      if (e.key.toLowerCase() === "z" && (e.metaKey || e.ctrlKey)) {
        // The last corner first, while a room is being traced; nothing during a move.
        if (points.length) setPoints(points.slice(0, -1))
        if (path) {
          const back =
            "points" in path && path.points.length > 2
              ? { ...path, points: path.points.slice(0, -1) }
              : null
          setPath(back)
          setAhead(null)
        }
        if (points.length || path || drag.current || rub) e.preventDefault()
        return
      }
      if (e.key === "Escape") pick("edit")
      if (e.key === "Delete" || e.key === "Backspace") removeChosen()
    }
  })
  useEffect(() => {
    const on = (e: KeyboardEvent) => keys.current(e)
    // Before the page, which undoes the last change.
    addEventListener("keydown", on, true)
    return () => removeEventListener("keydown", on, true)
  }, [])

  const wheel = useRef<(e: WheelEvent) => void>(() => {})
  useEffect(() => {
    wheel.current = (e) => {
      // Two fingers apart on a trackpad come as this too.
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault()
        if (!drag.current) zoomBy(Math.exp(-e.deltaY / 100), at(e))
      } else if (look) {
        e.preventDefault()
        if (drag.current) return
        const { a } = svg.current!.getScreenCTM()!
        const line = e.deltaMode ? 16 : 1
        lookAt({
          zoom,
          x: centre.x + (e.deltaX * line) / a,
          y: centre.y + (e.deltaY * line) / a,
        })
      }
    }
  })
  const board = useRef<HTMLDivElement>(null)
  useEffect(() => {
    const el = board.current!
    const on = (e: WheelEvent) => {
      if (svg.current!.contains(e.target as Node) || e.target === el)
        wheel.current(e)
    }
    // React listens without a way to keep the page still.
    el.addEventListener("wheel", on, { passive: false })
    return () => el.removeEventListener("wheel", on)
  }, [])

  const line =
    ahead?.points ?? (path && ("points" in path ? path.points : [path]))

  const metres = (v: number) => t("{n} m", { n: number(v, 1) })
  const outline = (r: PlanRoom) => r.poly.map((p) => p.join()).join(" ")

  return (
    <>
      <div
        ref={board}
        className="relative h-[70dvh] min-h-0 min-w-0 overflow-hidden rounded-3xl border bg-card lg:h-auto"
      >
        <svg
          ref={svg}
          viewBox={`${seen.x} ${seen.y} ${seen.w} ${seen.h}`}
          role="img"
          aria-label={t("Plan de {name}", { name: level.name })}
          className={cn(
            "absolute inset-x-3 top-14 bottom-14 h-[calc(100%-7rem)] w-[calc(100%-1.5rem)] touch-none overflow-visible select-none",
            tool === "edit" ? "cursor-default" : "cursor-crosshair"
          )}
          onPointerDown={onDown}
          onPointerMove={onMove}
          onPointerUp={onUp}
          onPointerCancel={onCancel}
          onPointerLeave={() => {
            setGhost(null)
            setAhead(null)
          }}
        >
          <Grid x={frame.x} y={frame.y} w={frame.w} h={frame.h} />
          {backdrop && <g pointerEvents="none">{behind}</g>}
          {under?.rooms
            .filter((r) => !r.out)
            .map((r) => (
              <polygon
                key={r.id}
                points={outline(r)}
                fill="none"
                stroke="var(--muted-foreground)"
                strokeOpacity={0.35}
                strokeWidth={0.06}
                strokeDasharray=".25 .15"
              />
            ))}
          {/* The terraces first: a room may stand on one. */}
          {[...rooms.filter((r) => r.out), ...indoor].map((r) => {
            const on = room?.id === r.id
            return (
              <polygon
                key={r.id}
                points={outline(r)}
                fill={
                  on
                    ? "var(--primary)"
                    : r.out
                      ? "var(--success)"
                      : "var(--foreground)"
                }
                fillOpacity={on ? 0.28 : r.out ? 0.12 : 0.05}
              />
            )
          })}
          {rooms.map((r) => {
            const [x, y] = middle(r.poly)
            return (
              <text
                key={r.id}
                x={x}
                y={y}
                textAnchor="middle"
                fontSize={0.32}
                fill="var(--foreground)"
                pointerEvents="none"
                // Over the names written on an imported plan.
                stroke={behind && backdrop ? "var(--card)" : undefined}
                strokeWidth={0.1}
                strokeLinejoin="round"
                paintOrder="stroke"
              >
                <tspan x={x}>{nameOf(r)}</tspan>
                <tspan
                  x={x}
                  dy={0.4}
                  fontSize={0.25}
                  fill="var(--muted-foreground)"
                >
                  {t("{n} m²", { n: number(area(r.poly), 1) })}
                </tspan>
              </text>
            )
          })}
          {slantedWalls(rooms).map((w) => (
            <line
              key={`${w.a}|${w.b}`}
              x1={w.a[0]}
              y1={w.a[1]}
              x2={w.b[0]}
              y2={w.b[1]}
              stroke={WALL}
              strokeWidth={0.12}
            />
          ))}
          {fillings.map((f) => (
            <rect
              key={[f.ax, f.c0, f.c1, f.a].join()}
              x={f.ax ? f.c0 : f.a}
              y={f.ax ? f.a : f.c0}
              width={f.ax ? f.c1 - f.c0 : f.b - f.a}
              height={f.ax ? f.b - f.a : f.c1 - f.c0}
              fill={WALL}
              stroke={WALL}
              strokeWidth={0.02}
            />
          ))}
          {/* A wall may go on along a terrace, where nothing is built. */}
          {walls
            .flatMap((w) => w.segs)
            .flatMap((s) => gapsAlong(list, s).map((p) => ({ ...s, ...p })))
            .map((s) => {
              const out = s.rooms.every((r) => r.out)
              if (s.gap && !out)
                return (
                  <line
                    key={[s.ax, s.c, s.a].join()}
                    {...ends(s)}
                    stroke="var(--foreground)"
                    strokeOpacity={0.7}
                    strokeWidth={0.05}
                    strokeDasharray=".12 .12"
                  />
                )
              return (
                <line
                  key={[s.ax, s.c, s.a].join()}
                  {...ends(s)}
                  stroke={out ? "var(--success)" : WALL}
                  strokeOpacity={out ? 0.6 : 1}
                  strokeWidth={out ? 0.05 : 0.12}
                  strokeDasharray={out ? ".2 .12" : undefined}
                  strokeLinecap="square"
                />
              )
            })}
          {fillings
            .filter((f) =>
              [f.c0, f.c1].every((c) =>
                faces.some(
                  (w) => w.ax === f.ax && w.c === c && w.a < f.b && w.b > f.a
                )
              )
            )
            .map((f) => (
              <rect
                key={[f.ax, f.c0, f.c1, f.a].join()}
                x={f.ax ? f.c0 : f.a}
                y={f.ax ? f.a : f.c0}
                width={f.ax ? f.c1 - f.c0 : f.b - f.a}
                height={f.ax ? f.b - f.a : f.c1 - f.c0}
                fill="var(--primary)"
              />
            ))}
          {faces.map((w) => (
            <line
              key={[w.ax, w.c, w.a].join()}
              {...ends(w)}
              stroke="var(--primary)"
              strokeWidth={0.2}
              strokeLinecap="round"
            />
          ))}
          {openings &&
            fitted.map((o) => (
              <Opening
                key={o.id}
                o={o}
                through={throughOf(o)}
                color={o === opening ? "var(--primary)" : "var(--foreground)"}
              />
            ))}
          {tool === "edit" &&
            walls.map((w, i) => (
              <line
                key={[w.ax, w.c, w.a].join()}
                {...ends(w)}
                data-wall={i}
                stroke="transparent"
                strokeWidth={0.45}
                className={w.ax ? "cursor-ew-resize" : "cursor-ns-resize"}
              />
            ))}
          {tool === "edit" &&
            openings &&
            fitted.map((o) => (
              <rect
                key={o.id}
                data-opening={o.id}
                x={o.axis === "x" ? o.from : o.at - 0.28}
                y={o.axis === "x" ? o.at - 0.28 : o.from}
                width={o.axis === "x" ? o.w : 0.56}
                height={o.axis === "x" ? 0.56 : o.w}
                fill="transparent"
                className="cursor-move"
              />
            ))}
          {shownCuts.map((k, i) => {
            const [cx, cy] = cutPoint(k)
            return (
              <g key={i}>
                <circle
                  cx={cx}
                  cy={cy}
                  r={0.13}
                  fill={k === cut ? "var(--warning)" : "var(--card)"}
                  stroke="var(--warning)"
                  strokeWidth={0.06}
                />
                {/* Easier to take hold of than the point itself. */}
                {(tool === "edit" || tool === "cut") && (
                  <circle
                    cx={cx}
                    cy={cy}
                    r={0.28}
                    data-cut={i}
                    fill="transparent"
                    className={k.ax ? "cursor-ns-resize" : "cursor-ew-resize"}
                  />
                )}
              </g>
            )
          })}
          <g pointerEvents="none">
            {tool === "window" &&
              glass.map((o) => (
                <Opening key={o.id} o={o} color="var(--primary)" ghost />
              ))}
            {ghost?.kind === "opening" && (
              <Opening o={ghost.o} color="var(--warning)" ghost />
            )}
            {line && (
              <polyline
                points={line.map((p) => p.join()).join(" ")}
                fill="none"
                stroke="var(--warning)"
                strokeWidth={0.12}
                strokeDasharray={tool === "share" ? ".12 .12" : undefined}
              />
            )}
            {line?.map((p, i) => (
              <circle
                key={i}
                cx={p[0]}
                cy={p[1]}
                r={0.1}
                fill="var(--warning)"
              />
            ))}
            {ghost?.kind === "cut" && (
              <circle
                cx={ghost.w.ax ? ghost.w.c : ghost.at}
                cy={ghost.w.ax ? ghost.at : ghost.w.c}
                r={0.2}
                fill="var(--warning)"
              />
            )}
            {rub && (
              <polygon
                points={rubOutline(...rub)}
                fill="var(--warning)"
                fillOpacity={0.25}
                stroke="var(--warning)"
                strokeWidth={0.05}
                strokeDasharray=".15 .1"
              />
            )}
            {points.length > 0 && (
              <>
                <polyline
                  points={[...points, next ?? points.at(-1)!]
                    .map((p) => p.join())
                    .join(" ")}
                  fill="var(--warning)"
                  fillOpacity={0.15}
                  stroke="var(--warning)"
                  strokeWidth={0.08}
                />
                {points.map((p, i) => (
                  <circle
                    key={i}
                    cx={p[0]}
                    cy={p[1]}
                    r={i ? 0.1 : 0.2}
                    fill="var(--warning)"
                  />
                ))}
              </>
            )}
          </g>
        </svg>
        <div className="absolute top-3 left-3 flex max-w-[calc(100%-1.5rem)] [scrollbar-width:none] gap-1 overflow-x-auto rounded-xl border bg-popover p-1">
          {TOOLS.filter((x) => x.id !== "erase" || erased).map(
            ({ id, label, icon: Icon }) => (
              <Button
                key={id}
                size="sm"
                variant={tool === id ? "default" : "ghost"}
                aria-pressed={tool === id}
                onClick={() => pick(id)}
              >
                <Icon /> {label}
              </Button>
            )
          )}
        </div>
        <div className="absolute right-3 bottom-3 flex flex-wrap items-center justify-end gap-2">
          <div className={cn(FLOATING, "flex rounded-xl")}>
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={t("Dézoomer")}
              title={t("Dézoomer")}
              disabled={zoom <= 1}
              onClick={() => zoomBy(1 / NEARER)}
            >
              <Minus />
            </Button>
            <Button
              size="icon-sm"
              variant="ghost"
              aria-label={t("Zoomer")}
              title={t("Zoomer")}
              disabled={zoom >= NEAREST}
              onClick={() => zoomBy(NEARER)}
            >
              <Plus />
            </Button>
          </div>
          {behind && (
            <Button
              size="sm"
              className={EYE}
              aria-pressed={backdrop}
              onClick={() => setBackdrop(!backdrop)}
            >
              {backdrop ? <Eye /> : <EyeOff />}
              {t("Plan importé")}
            </Button>
          )}
          <Button
            size="sm"
            className={EYE}
            aria-pressed={openings}
            onClick={() => {
              setOpenings(!openings)
              if (chosen?.kind === "opening") setChosen(null)
              if (tool === "door" || tool === "window") pick("edit")
            }}
          >
            {openings ? <Eye /> : <EyeOff />}
            {t("Portes et fenêtres")}
          </Button>
        </div>
        {children}
      </div>
      <Panel>
        <p className="text-sm text-muted-foreground">
          {tool === "window" && glass.length > 0
            ? t(
                "Cliquez sur une fenêtre en couleur pour l’ajouter au plan telle quelle, ou ailleurs sur un mur pour en percer une."
              )
            : TOOLS.find((x) => x.id === tool)!.help}
        </p>
        {tool === "erase" && !!erased?.length && (
          <Button variant="outline" onClick={() => onErased?.([])}>
            <RotateCcw /> {t("Rétablir ce qui a été effacé")}
          </Button>
        )}
        {wall && (
          <>
            <PanelTitle>{t("Mur")}</PanelTitle>
            <ChoiceRow
              icon={wall.ax ? <MoveHorizontal /> : <MoveVertical />}
              title={metres(wall.b - wall.a)}
              detail={wall.rooms.map(nameOf).join(", ")}
            />
            <div className="grid grid-cols-2 gap-2">
              <Button
                variant="outline"
                disabled={wall.b - wall.a < 0.8}
                onClick={() => {
                  const place = cutPlace(wall, (wall.a + wall.b) / 2)
                  if (place !== null) cutAt(wall, place)
                }}
              >
                <Scissors /> {t("Séparer")}
              </Button>
              <Button
                variant="outline"
                disabled={typeof joined !== "object" && (bare || !built)}
                onClick={removeChosen}
              >
                <Trash2 /> {t("Supprimer")}
              </Button>
            </div>
            {thin && (
              <>
                <Button variant="outline" onClick={thinned}>
                  <FoldVertical className={wall.ax ? "rotate-90" : undefined} />{" "}
                  {t("Affiner le mur")}
                </Button>
                <p className="text-xs text-muted-foreground">
                  {t(
                    "Il devient une cloison fine, au milieu de son épaisseur."
                  )}
                </p>
              </>
            )}
            {typeof joined === "object" &&
              joined?.keep.id !== joined?.gone.id && (
                <p className="text-xs text-muted-foreground">
                  {t("Supprimer ce mur réunit {a} et {b}.", {
                    a: nameOf(joined!.keep),
                    b: nameOf(joined!.gone),
                  })}
                </p>
              )}
            {built && (
              <>
                <label className="flex items-center justify-between gap-3 text-sm font-medium">
                  {t("Sans mur")}
                  <Switch checked={bare} onCheckedChange={setBare} />
                </label>
                <p className="text-xs text-muted-foreground">
                  {t("Les pièces gardent leur limite, rien n’est construit.")}
                </p>
              </>
            )}
          </>
        )}
        {cut && (
          <>
            <PanelTitle>{t("Point de séparation")}</PanelTitle>
            <Button variant="outline" onClick={removeChosen}>
              <Trash2 /> {t("Supprimer")}
            </Button>
          </>
        )}
        {opening && (
          <OpeningSettings
            key={opening.id}
            o={opening}
            onWidth={(w) => {
              const spot = openingSpot(
                indoor,
                level.openings,
                openingMiddle(opening),
                w,
                opening,
                0.1
              )
              if (spot) setOpening({ ...opening, ...spot })
            }}
            onChange={setOpening}
            onRemove={removeChosen}
          />
        )}
        {!wall && !cut && !opening && actions}
        {level.rooms.length > 0 && !wall && !cut && !opening && (
          <PanelTitle>{t("Pièces")}</PanelTitle>
        )}
        {!wall &&
          !cut &&
          !opening &&
          level.rooms.map((r) => (
            <div key={r.id} className="grid gap-3">
              <ChoiceRow
                icon={<SquareDashed />}
                title={nameOf(r)}
                detail={t("{n} m²", { n: number(area(r.poly), 1) })}
                on={room?.id === r.id}
                onClick={() => {
                  setTool("edit")
                  setChosen({ kind: "room", id: r.id })
                }}
              />
              {room?.id === r.id && (
                <div className="grid gap-3 px-1 pb-2">
                  {roomSettings(room)}
                  <Button variant="outline" onClick={removeChosen}>
                    <Trash2 /> {t("Effacer le tracé")}
                  </Button>
                </div>
              )}
            </div>
          ))}
      </Panel>
    </>
  )
}

function OpeningSettings({
  o,
  onWidth,
  onChange,
  onRemove,
}: {
  o: PlanOpening
  onWidth: (w: number) => void
  onChange: (o: PlanOpening) => void
  onRemove: () => void
}) {
  const title =
    o.kind === "door"
      ? t("Porte")
      : o.kind === "gate"
        ? t("Porte de garage")
        : o.full
          ? t("Porte-fenêtre")
          : t("Fenêtre")
  return (
    <>
      <PanelTitle>{title}</PanelTitle>
      <Field label={t("Largeur (m)")}>
        <MetresInput value={o.w} min={0.5} max={6} onChange={onWidth} />
      </Field>
      {o.kind === "window" && (
        <label className="flex items-center justify-between gap-3 text-sm font-medium">
          {t("Jusqu’au sol")}
          <Switch
            checked={!!o.full}
            onCheckedChange={(full) =>
              onChange({ ...o, full, sill: undefined })
            }
          />
        </label>
      )}
      {o.kind !== "window" && (
        <label className="flex items-center justify-between gap-3 text-sm font-medium">
          {t("Porte de garage")}
          <Switch
            checked={o.kind === "gate"}
            onCheckedChange={(on) =>
              onChange({ ...o, kind: on ? "gate" : "door" })
            }
          />
        </label>
      )}
      {o.kind === "door" && (
        <label className="flex items-center justify-between gap-3 text-sm font-medium">
          {t("Porte coulissante")}
          <Switch
            checked={!!o.slide}
            onCheckedChange={(slide) => onChange({ ...o, slide })}
          />
        </label>
      )}
      {o.kind === "door" && o.slide && (
        <Button
          variant="outline"
          onClick={() => onChange({ ...o, hinge: !o.hinge })}
        >
          <ArrowLeftRight /> {t("Ouverture")}
        </Button>
      )}
      {o.kind === "door" && !o.slide && (
        <div className="grid grid-cols-2 gap-2">
          <Button
            variant="outline"
            onClick={() => onChange({ ...o, hinge: !o.hinge })}
          >
            <ArrowLeftRight /> {t("Charnières")}
          </Button>
          <Button
            variant="outline"
            onClick={() => onChange({ ...o, flip: !o.flip })}
          >
            <ArrowUpDown /> {t("Ouverture")}
          </Button>
        </div>
      )}
      <Button variant="outline" onClick={onRemove}>
        <Trash2 /> {t("Supprimer")}
      </Button>
    </>
  )
}
