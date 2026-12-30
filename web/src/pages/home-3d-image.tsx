import { useEffect, useMemo, useRef, useState } from "react"
import type { PointerEvent as ReactPointerEvent, ReactNode } from "react"
import { Navigate, useNavigate } from "react-router"
import { useMutation } from "@tanstack/react-query"
import {
  ArrowLeft,
  ChevronLeft,
  ChevronRight,
  Crosshair,
  FlipHorizontal2,
  Loader2,
  RotateCw,
  Ruler,
} from "lucide-react"
import { toast } from "sonner"
import { errorText, number } from "@/lib/format"
import {
  boxOf,
  levelOf,
  round,
  type PlanLevel,
  type Point,
} from "@/lib/home-plan"
import { t } from "@/lib/i18n"
import { changeDraft, type Draft } from "@/lib/plan-draft"
import {
  alignTwo,
  around,
  imageFrom,
  laidFrom,
  laidTransform,
  middleOf,
  nextTo,
  onFloor,
  onImage,
  straightLine,
  stretch,
  withImage,
  type Cut,
  type ImagePlace,
  type Laid,
} from "@/lib/plan-image"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import {
  openedImage,
  openImage,
  type OpenedImage,
} from "@/components/home3d/opened-image"
import {
  ChoiceRow,
  Choices,
  Field,
  Grid,
  Panel,
  Turn,
} from "@/components/home3d/parts"
import { cutOut, jpeg, sendImage } from "@/components/home3d/read-image"
import { useOpenDraft } from "@/components/home3d/use-home"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { BrandLoader } from "@/components/brand"
import { WORK } from "./home-3d"

/** Lays the image of a plan on a floor: what is kept of it, its scale, its place. */
export function Home3dImagePage() {
  const { view, draft } = useOpenDraft()
  const [image] = useState(openedImage)
  if (!image || (view.data && (!view.data.can_edit || view.data.unreadable)))
    return <Navigate to="/maison-3d" replace />
  if (!draft)
    return <BrandLoader label={t("Chargement")} className="h-[60dvh]" />
  return <Laying image={image} draft={draft} />
}

type Sheet = { page: number; canvas: HTMLCanvasElement; url: string }

function Laying({ image, draft }: { image: OpenedImage; draft: Draft }) {
  const { drawing } = image
  const [page, setPage] = useState(0)
  const [sheet, setSheet] = useState<Sheet | null>(null)
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    let left = false
    let url = ""
    const draw = async () => {
      const canvas = await drawing.page(page)
      const made = URL.createObjectURL(await jpeg(canvas))
      if (left) return URL.revokeObjectURL(made)
      url = made
      setSheet({ page, canvas, url })
    }
    draw().catch((e) => !left && setError(errorText(e)))
    return () => {
      left = true
      if (url) URL.revokeObjectURL(url)
    }
  }, [drawing, page])
  if (error)
    return (
      <p role="alert" className="text-sm text-destructive">
        {error}
      </p>
    )
  if (sheet?.page !== page)
    return <BrandLoader label={t("Chargement")} className="h-[60dvh]" />
  return (
    <SheetSteps
      key={page}
      image={image}
      draft={draft}
      sheet={sheet}
      pages={
        drawing.pages > 1 && (
          <div className="flex items-center gap-2 text-sm font-medium">
            <span className="flex-1">
              {t("Page {n} sur {total}", { n: page + 1, total: drawing.pages })}
            </span>
            <Button
              variant="outline"
              size="icon"
              aria-label={t("Page précédente")}
              disabled={!page}
              onClick={() => setPage(page - 1)}
            >
              <ChevronLeft />
            </Button>
            <Button
              variant="outline"
              size="icon"
              aria-label={t("Page suivante")}
              disabled={page === drawing.pages - 1}
              onClick={() => setPage(page + 1)}
            >
              <ChevronRight />
            </Button>
          </div>
        )
      }
    />
  )
}

type Step = "cut" | "scale" | "place"

const length = ([a, b]: [Point, Point]) => Math.hypot(b[0] - a[0], b[1] - a[1])

function SheetSteps({
  image,
  draft,
  sheet,
  pages,
}: {
  image: OpenedImage
  draft: Draft
  sheet: Sheet
  pages: ReactNode
}) {
  const navigate = useNavigate()
  const { width, height } = sheet.canvas
  const { plan } = draft
  // Nothing drawn yet: the room that comes with a new plan is not one of the home.
  const blank = draft.fresh && draft.plan === draft.start
  const to: ImagePlace = image.to ?? {
    level: plan.buildings[0].levels[plan.buildings[0].ground].id,
  }
  const own = "level" in to ? levelOf(plan, to.level) : null
  const building =
    "level" in to
      ? own?.building
      : plan.buildings.find((b) => b.id === to.building)
  const beside = building && !blank ? nextTo(building, to) : null
  const drawn = own && !blank && own.level.rooms.length ? own.level : null

  const whole: Cut = { x: 0, y: 0, w: width, h: height }
  const [step, setStep] = useState<Step>(image.again ? "scale" : "cut")
  const [cut, setCut] = useState(whole)
  const middle = middleOf(cut)
  /** Where it was put; none: in the middle of the floor. */
  const [put, setPut] = useState<Laid | null>(() =>
    image.again && own?.level.image
      ? laidFrom(own.level.image, width, height)
      : null
  )
  const [asked, setLine] = useState<[Point, Point] | null>(null)
  const line: [Point, Point] = asked ?? [
    [cut.x + cut.w * 0.15, middle[1]],
    [cut.x + cut.w * 0.85, middle[1]],
  ]
  const [metres, setMetres] = useState<number | null>(() =>
    put ? put.k * length(line) : null
  )
  const [typed, setTyped] = useState(() => (metres ? number(metres, 2) : ""))

  const k = metres && metres / length(line)
  let laid: Laid | null = null
  if (k) {
    const box = boxOf(
      [drawn, beside].flatMap((l) => l?.rooms ?? []).flatMap((r) => r.poly)
    )
    laid = put
      ? { ...put, k }
      : {
          of: box ? middle : line[0],
          at: box
            ? [(box.x0 + box.x1) / 2, (box.y0 + box.y1) / 2]
            : // The end of the line, often on a wall, where a corner may be drawn.
              [
                round((line[0][0] - cut.x) * k, 0.5),
                round((line[0][1] - cut.y) * k, 0.5),
              ],
          k,
          rot: 0,
          flip: false,
        }
  }

  const leave = () => {
    openImage(null)
    navigate(blank ? "/maison-3d" : "/maison-3d/modifier/etages")
  }
  const save = useMutation({
    mutationFn: async (l: Laid) => {
      const same =
        image.again && cut.w === width && cut.h === height && own?.level.image
      const id = same
        ? same.id
        : await sendImage(await cutOut(sheet.canvas, cut))
      return imageFrom(id, l, cut)
    },
    onSuccess: (placed) => {
      const { plan: next, level } = withImage(plan, to, placed, blank)
      changeDraft(() => next)
      openImage(null)
      navigate("/maison-3d/modifier/pieces", { state: { level } })
    },
    onError: (e) => toast.error(errorText(e)),
  })

  const now = step === "place" && !laid ? "scale" : step
  const name = "level" in to ? own?.level.name : to.name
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
            {t("Caler le plan")}
          </span>
        }
        actions={
          <>
            <span className="max-w-72 truncate text-sm text-muted-foreground">
              {[name, image.drawing.file].filter(Boolean).join(" · ")}
            </span>
            <Choices
              label={t("Étape")}
              value={now}
              choices={[
                { id: "cut", label: t("Cadre") },
                { id: "scale", label: t("Échelle") },
                { id: "place", label: t("Alignement") },
              ]}
              onChange={setStep}
            />
            <Button variant="outline" onClick={leave}>
              {t("Annuler")}
            </Button>
          </>
        }
      />
      <div className={cn(WORK, "lg:grid-cols-[minmax(0,1fr)_22rem]")}>
        {now === "cut" && (
          <>
            <CutView sheet={sheet} cut={cut} onChange={setCut} />
            <Panel>
              {pages}
              <p className="text-sm text-muted-foreground">
                {t(
                  "Gardez seulement l’étage voulu : déplacez les coins du cadre."
                )}
              </p>
              <Button variant="outline" onClick={() => setCut(whole)}>
                {t("Toute l’image")}
              </Button>
              <Button onClick={() => setStep("scale")}>{t("Continuer")}</Button>
            </Panel>
          </>
        )}
        {now === "scale" && (
          <>
            <ScaleView
              sheet={sheet}
              cut={cut}
              line={line}
              label={metres ? t("{n} m", { n: number(metres, 2) }) : "?"}
              onChange={setLine}
            />
            <Panel>
              <p className="text-sm text-muted-foreground">
                {t(
                  "Placez la ligne sur une longueur connue, puis indiquez sa mesure."
                )}
              </p>
              <Field label={t("Longueur de la ligne (m)")}>
                <Input
                  inputMode="decimal"
                  value={typed}
                  onChange={(e) => {
                    setTyped(e.target.value)
                    const v = parseFloat(e.target.value.replace(",", "."))
                    setMetres(v > 0 && v <= 200 ? v : null)
                  }}
                />
              </Field>
              {k && (
                <ChoiceRow
                  icon={<Ruler />}
                  title={t("{w} × {d} m", {
                    w: number(cut.w * k, 1),
                    d: number(cut.h * k, 1),
                  })}
                  detail={t("Taille du plan")}
                />
              )}
              <div className="grid grid-cols-2 gap-2">
                <Button variant="outline" onClick={() => setStep("cut")}>
                  {t("Retour")}
                </Button>
                <Button disabled={!laid} onClick={() => setStep("place")}>
                  {t("Continuer")}
                </Button>
              </div>
            </Panel>
          </>
        )}
        {now === "place" && laid && (
          <PlaceStep
            sheet={sheet}
            cut={cut}
            laid={laid}
            drawn={drawn}
            beside={beside}
            saving={save.isPending}
            onChange={setPut}
            onBack={() => setStep("scale")}
            onDone={() => save.mutate(laid)}
          />
        )}
      </div>
    </>
  )
}

// ---------- The views ----------

const pointIn = (
  svg: SVGSVGElement,
  e: { clientX: number; clientY: number }
): Point => {
  const m = svg.getScreenCTM()!.inverse()
  const p = new DOMPoint(e.clientX, e.clientY).matrixTransform(m)
  return [p.x, p.y]
}

/** A frame for what is drawn, with what follows the pointer in it. */
function Canvas({
  box,
  label,
  className,
  onDown,
  onMove,
  onUp,
  onKeys,
  children,
}: {
  box: Cut
  label: string
  className?: string
  /** What is taken hold of, if anything. */
  onDown: (p: Point, of: string | undefined) => boolean
  onMove: (p: Point) => void
  onUp?: () => void
  onKeys?: (dx: number, dy: number) => void
  children: ReactNode
}) {
  const svg = useRef<SVGSVGElement>(null)
  const up = () => onUp?.()
  return (
    <div className="relative h-[60dvh] min-h-0 min-w-0 overflow-hidden rounded-3xl border bg-card lg:h-auto">
      <svg
        ref={svg}
        viewBox={`${box.x} ${box.y} ${box.w} ${box.h}`}
        role="img"
        aria-label={label}
        tabIndex={onKeys ? 0 : undefined}
        className={cn(
          "absolute inset-3 h-[calc(100%-1.5rem)] w-[calc(100%-1.5rem)] touch-none overflow-visible outline-none select-none",
          className
        )}
        onPointerDown={(e: ReactPointerEvent<SVGSVGElement>) => {
          if (e.button || !e.isPrimary) return
          const of = (e.target as SVGElement).dataset.hold
          if (onDown(pointIn(e.currentTarget, e), of))
            e.currentTarget.setPointerCapture(e.pointerId)
        }}
        onPointerMove={(e) => onMove(pointIn(e.currentTarget, e))}
        onPointerUp={up}
        onPointerCancel={up}
        onKeyDown={(e) => {
          const way = {
            ArrowLeft: [-1, 0],
            ArrowRight: [1, 0],
            ArrowUp: [0, -1],
            ArrowDown: [0, 1],
          }[e.key]
          if (!way || !onKeys) return
          e.preventDefault()
          const by = e.shiftKey ? 0.1 : 0.01
          onKeys(way[0] * by, way[1] * by)
        }}
      >
        {children}
      </svg>
    </div>
  )
}

/** The part of the sheet that is kept, in its pixels. */
const Part = ({ sheet, cut }: { sheet: Sheet; cut: Cut }) => (
  <svg
    x={cut.x}
    y={cut.y}
    width={cut.w}
    height={cut.h}
    viewBox={`${cut.x} ${cut.y} ${cut.w} ${cut.h}`}
  >
    <image
      href={sheet.url}
      width={sheet.canvas.width}
      height={sheet.canvas.height}
    />
  </svg>
)

const spaced = (c: Cut, by: number): Cut => ({
  x: c.x - by,
  y: c.y - by,
  w: c.w + 2 * by,
  h: c.h + 2 * by,
})

/** The point itself stays in sight. */
function Handle({
  at,
  size,
  name,
  className = "cursor-move",
}: {
  at: Point
  size: number
  name: string
  className?: string
}) {
  return (
    <g>
      <circle
        cx={at[0]}
        cy={at[1]}
        r={size * 1.4}
        fill="var(--primary)"
        fillOpacity={0.25}
        stroke="var(--primary)"
        strokeWidth={size * 0.4}
      />
      <circle
        cx={at[0]}
        cy={at[1]}
        r={size * 3.5}
        data-hold={name}
        fill="transparent"
        className={className}
      />
    </g>
  )
}

function CutView({
  sheet,
  cut,
  onChange,
}: {
  sheet: Sheet
  cut: Cut
  onChange: (c: Cut) => void
}) {
  const { width: w, height: h } = sheet.canvas
  const unit = Math.max(w, h) / 100
  /** The corner that does not move. */
  const held = useRef<Point | null>(null)
  const x1 = cut.x + cut.w
  const y1 = cut.y + cut.h
  const corners: Point[] = [
    [cut.x, cut.y],
    [x1, cut.y],
    [x1, y1],
    [cut.x, y1],
  ]
  const clamp = (v: number, max: number) =>
    Math.round(Math.max(0, Math.min(max, v)))
  return (
    <Canvas
      box={spaced({ x: 0, y: 0, w, h }, unit * 2)}
      label={t("Cadre")}
      onDown={(_, of) => {
        held.current = of ? corners[(Number(of) + 2) % 4] : null
        return !!of
      }}
      onMove={(p) => {
        const from = held.current
        if (!from) return
        const x = clamp(p[0], w)
        const y = clamp(p[1], h)
        // Never thinner than what can be taken hold of.
        if (Math.min(Math.abs(x - from[0]), Math.abs(y - from[1])) < unit * 5)
          return
        onChange({
          x: Math.min(x, from[0]),
          y: Math.min(y, from[1]),
          w: Math.abs(x - from[0]),
          h: Math.abs(y - from[1]),
        })
      }}
      onUp={() => {
        held.current = null
      }}
    >
      <image href={sheet.url} width={w} height={h} />
      <path
        d={`M0 0H${w}V${h}H0ZM${cut.x} ${cut.y}V${y1}H${x1}V${cut.y}Z`}
        fill="#000"
        fillOpacity={0.55}
      />
      <rect
        x={cut.x}
        y={cut.y}
        width={cut.w}
        height={cut.h}
        fill="none"
        stroke="var(--primary)"
        strokeWidth={unit * 0.3}
      />
      {corners.map((c, i) => (
        <Handle
          key={i}
          at={c}
          size={unit}
          name={String(i)}
          className={i % 2 ? "cursor-nesw-resize" : "cursor-nwse-resize"}
        />
      ))}
    </Canvas>
  )
}

function ScaleView({
  sheet,
  cut,
  line,
  label,
  onChange,
}: {
  sheet: Sheet
  cut: Cut
  line: [Point, Point]
  label: string
  onChange: (l: [Point, Point]) => void
}) {
  const unit = Math.max(cut.w, cut.h) / 100
  const held = useRef<number | null>(null)
  const [a, b] = line
  const wide = unit * (label.length * 1.6 + 3)
  // Beside the line, not over what it measures.
  const side = Math.abs(b[0] - a[0]) > Math.abs(b[1] - a[1])
  const tag: Point = [
    (a[0] + b[0]) / 2 + (side ? 0 : wide / 2 + unit * 2),
    (a[1] + b[1]) / 2 - (side ? unit * 4 : 0),
  ]
  return (
    <Canvas
      box={spaced(cut, unit * 3)}
      label={t("Échelle")}
      onDown={(_, of) => {
        held.current = of ? Number(of) : null
        return !!of
      }}
      onMove={(p) => {
        const i = held.current
        if (i === null) return
        const to: Point = [
          Math.max(cut.x, Math.min(cut.x + cut.w, p[0])),
          Math.max(cut.y, Math.min(cut.y + cut.h, p[1])),
        ]
        const fixed = line[1 - i]
        if (length([fixed, to]) < unit * 3) return
        const end = straightLine(fixed, to)
        onChange(i ? [fixed, end] : [end, fixed])
      }}
      onUp={() => {
        held.current = null
      }}
    >
      <Part sheet={sheet} cut={cut} />
      <line
        x1={a[0]}
        y1={a[1]}
        x2={b[0]}
        y2={b[1]}
        stroke="var(--primary)"
        strokeWidth={unit * 0.5}
      />
      <Handle at={a} size={unit} name="0" />
      <Handle at={b} size={unit} name="1" />
      <g transform={`translate(${tag.join(" ")})`} pointerEvents="none">
        <rect
          x={-wide / 2}
          y={-unit * 2}
          width={wide}
          height={unit * 4}
          rx={unit}
          fill="oklch(0.17 0.03 262)"
        />
        <text
          y={unit * 0.9}
          fontSize={unit * 2.6}
          textAnchor="middle"
          fill="#fff"
        >
          {label}
        </text>
      </g>
    </Canvas>
  )
}

const Rooms = ({ level, faint }: { level: PlanLevel; faint?: boolean }) => (
  <g pointerEvents="none">
    {level.rooms
      .filter((r) => !r.out)
      .map((r) => (
        <polygon
          key={r.id}
          points={r.poly.map((p) => p.join()).join(" ")}
          fill="var(--primary)"
          fillOpacity={0.06}
          stroke="var(--primary)"
          strokeWidth={0.07}
          strokeDasharray={faint ? ".25 .15" : undefined}
        />
      ))}
  </g>
)

/** Every metre, over the image: whether its walls lean shows. */
const lines = ({ x, y, w, h }: Cut) => [
  ...Array.from(
    { length: Math.ceil(w) },
    (_, i) => `M${Math.ceil(x) + i} ${y}v${h}`
  ),
  ...Array.from(
    { length: Math.ceil(h) },
    (_, i) => `M${x} ${Math.ceil(y) + i}h${w}`
  ),
]

/** What is asked for, one after the other, to put two points of the image over two of the floor. */
type Picks = { a?: Point; toA?: Point; b?: Point }

function PlaceStep({
  sheet,
  cut,
  laid,
  drawn,
  beside,
  saving,
  onChange,
  onBack,
  onDone,
}: {
  sheet: Sheet
  cut: Cut
  laid: Laid
  /** The floor itself, when it has rooms, and the one next to it. */
  drawn: PlanLevel | null
  beside: PlanLevel | null
  saving: boolean
  onChange: (l: Laid) => void
  onBack: () => void
  onDone: () => void
}) {
  const under = drawn ?? beside
  const corners = useMemo(
    () => [drawn, beside].flatMap((l) => l?.rooms ?? []).flatMap((r) => r.poly),
    [drawn, beside]
  )
  // Still while the image moves, whatever its orientation.
  const [box] = useState(() => {
    const [x, y] = onFloor(laid, middleOf(cut))
    const r = (Math.hypot(cut.w, cut.h) * laid.k) / 2
    const b = boxOf([...corners, [x - r, y - r], [x + r, y + r]])!
    return { x: b.x0, y: b.y0, w: b.x1 - b.x0, h: b.y1 - b.y0 }
  })
  const drag = useRef<{ from: Point; at: Point } | null>(null)
  const [picks, setPicks] = useState<Picks | null>(null)
  const [hover, setHover] = useState<Point | null>(null)
  const [off, setOff] = useState<number | null>(null)

  /** A point of the image, then the one of the floor it goes to. */
  const onPlan = !!picks && !!picks.a && (!picks.toA || !!picks.b)
  const snap = (p: Point): Point => {
    if (!onPlan) return p
    const near = corners
      .map((c) => ({ c, d: Math.hypot(c[0] - p[0], c[1] - p[1]) }))
      .sort((x, y) => x.d - y.d)[0]
    return near && near.d < 0.4 ? near.c : p
  }
  const pick = (p: Point) => {
    if (!picks) return
    const { a, toA, b } = picks
    if (!a) setPicks({ a: onImage(laid, p) })
    else if (!toA) setPicks({ a, toA: p })
    else if (!b) {
      const q = onImage(laid, p)
      // Too close to the first to tell how it is turned.
      if (length([a, q]) * laid.k > 0.5) setPicks({ a, toA, b: q })
    } else if (length([toA, p]) > 0.5) {
      const ratio = stretch(laid, a, toA, b, p)
      setOff(Math.abs(ratio - 1) > 0.02 ? ratio : null)
      onChange(alignTwo(laid, a, toA, b, p))
      setPicks(null)
      setHover(null)
    }
  }
  const change = (c: Partial<Pick<Laid, "rot" | "flip">>) =>
    onChange(around(laid, middleOf(cut), c))
  const floor = (under ?? null)?.name ?? ""
  const help = !picks
    ? null
    : !picks.a
      ? t("Cliquez sur un angle de mur de l’image.")
      : !picks.toA
        ? t("Cliquez sur le même angle de « {name} ».", { name: floor })
        : !picks.b
          ? t("Cliquez sur un second angle de l’image, loin du premier.")
          : t("Cliquez sur le même angle de « {name} ».", { name: floor })
  const mark = (p: Point, color: string) => (
    <path
      d={`M${p[0] - 0.25} ${p[1]}h.5M${p[0]} ${p[1] - 0.25}v.5`}
      stroke={color}
      strokeWidth={0.07}
      pointerEvents="none"
    />
  )
  return (
    <>
      <Canvas
        box={spaced(box, 0.5)}
        label={t("Alignement")}
        className={picks ? "cursor-crosshair" : "cursor-move"}
        onDown={(p) => {
          if (picks) {
            pick(snap(p))
            return false
          }
          drag.current = { from: p, at: laid.at }
          return true
        }}
        onMove={(p) => {
          if (picks) return setHover(snap(p))
          const d = drag.current
          if (!d) return
          setOff(null)
          onChange({
            ...laid,
            at: [d.at[0] + p[0] - d.from[0], d.at[1] + p[1] - d.from[1]],
          })
        }}
        onUp={() => {
          drag.current = null
        }}
        onKeys={(dx, dy) =>
          onChange({ ...laid, at: [laid.at[0] + dx, laid.at[1] + dy] })
        }
      >
        {/* To take hold of it from anywhere. */}
        <Grid {...box} />
        <g transform={laidTransform(laid)} opacity={0.7}>
          <Part sheet={sheet} cut={cut} />
        </g>
        <g pointerEvents="none">
          {lines(box).map((d) => (
            <path
              key={d}
              d={d}
              stroke="var(--primary)"
              strokeOpacity={0.25}
              strokeWidth={0.02}
            />
          ))}
        </g>
        {beside && <Rooms level={beside} faint={!!drawn} />}
        {drawn && <Rooms level={drawn} />}
        {picks?.a && mark(onFloor(laid, picks.a), "var(--warning)")}
        {picks?.toA && mark(picks.toA, "var(--primary)")}
        {picks?.b && mark(onFloor(laid, picks.b), "var(--warning)")}
        {picks &&
          hover &&
          mark(hover, onPlan ? "var(--primary)" : "var(--warning)")}
      </Canvas>
      <Panel>
        <p className="text-sm text-muted-foreground">
          {help ??
            (under
              ? t("Déplacez l’image pour la poser sur « {name} ».", {
                  name: under.name,
                })
              : t("Redressez l’image si ses murs penchent."))}
        </p>
        <Turn
          label={t("Orientation")}
          value={laid.rot}
          step={0.5}
          onChange={(rot) => change({ rot })}
        />
        <div className="grid grid-cols-2 gap-2">
          <Button
            variant="outline"
            onClick={() => change({ rot: laid.rot + 90 })}
          >
            <RotateCw /> {t("Quart de tour")}
          </Button>
          <Button
            variant="outline"
            aria-pressed={laid.flip}
            onClick={() => change({ flip: !laid.flip })}
          >
            <FlipHorizontal2 /> {t("Miroir")}
          </Button>
        </div>
        {under && (
          <Button
            variant="outline"
            aria-pressed={!!picks}
            onClick={() => {
              setPicks(picks ? null : {})
              setHover(null)
              setOff(null)
            }}
          >
            <Crosshair />
            {picks ? t("Annuler") : t("Aligner sur deux points communs")}
          </Button>
        )}
        {off && (
          <p role="status" className="text-sm text-warning">
            {t(
              "L’écart entre les deux points diffère de {n} % : vérifiez l’échelle.",
              { n: number(Math.abs(off - 1) * 100, 0) }
            )}
          </p>
        )}
        <div className="grid grid-cols-2 gap-2">
          <Button variant="outline" onClick={onBack}>
            {t("Retour")}
          </Button>
          <Button disabled={saving || !!picks} onClick={onDone}>
            {saving && <Loader2 className="animate-spin" />}
            {t("Tracer les pièces")}
          </Button>
        </div>
      </Panel>
    </>
  )
}
