import {
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
  type ReactNode,
} from "react"
import {
  ArrowDown,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  RotateCcw,
  RotateCw,
  type LucideIcon,
} from "lucide-react"
import { t } from "@/lib/i18n"
import { number } from "@/lib/format"
import { turn } from "@/lib/home-plan"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group"

/** What stands over the 3D view: readable by day as by night. */
export const FLOATING =
  "dark border border-white/10 bg-[oklch(0.17_0.03_262/85%)] text-white shadow-sm"

export type Choice<T extends string> = {
  id: T
  label: string
  icon?: LucideIcon
}

export function Choices<T extends string>({
  value,
  choices,
  onChange,
  label,
  vertical = false,
  floating = false,
  className,
}: {
  value: T | null
  choices: Choice<T>[]
  onChange: (v: T) => void
  /** What is chosen, for a screen reader. */
  label: string
  vertical?: boolean
  floating?: boolean
  className?: string
}) {
  return (
    <ToggleGroup
      type="single"
      value={value ?? ""}
      onValueChange={(v) => v && onChange(v as T)}
      aria-label={label}
      orientation={vertical ? "vertical" : "horizontal"}
      spacing={1}
      className={cn(
        "max-w-full [scrollbar-width:none] overflow-auto rounded-xl p-1",
        floating ? FLOATING : "shrink-0 bg-muted",
        className
      )}
    >
      {choices.map(({ id, label: text, icon: Icon }) => (
        <ToggleGroupItem
          key={id}
          value={id}
          className={cn(
            "h-7 justify-start rounded-lg px-2.5",
            floating
              ? "text-white/75 hover:bg-white/10 hover:text-white data-[state=on]:bg-primary data-[state=on]:text-primary-foreground"
              : "text-muted-foreground data-[state=on]:bg-background data-[state=on]:text-foreground"
          )}
        >
          {Icon && <Icon className="size-4" aria-hidden />}
          {text}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  )
}

/** The side of a page of the home: what is chosen and its settings. */
export function Panel({
  children,
  className,
}: {
  children: ReactNode
  className?: string
}) {
  return (
    <section
      className={cn(
        "flex min-h-0 min-w-0 [scrollbar-width:thin] flex-col gap-3 overflow-y-auto rounded-3xl border bg-card p-4",
        className
      )}
    >
      {children}
    </section>
  )
}

export function PanelTitle({
  children,
  end,
}: {
  children: ReactNode
  end?: ReactNode
}) {
  return (
    <div className="flex items-center justify-between gap-2 pt-1">
      <h2 className="min-w-0 truncate font-semibold">{children}</h2>
      {end}
    </div>
  )
}

/** A line to choose, with what it says on its right. */
export function ChoiceRow({
  icon,
  title,
  detail,
  on = false,
  onClick,
  end,
}: {
  icon?: ReactNode
  title: string
  detail?: ReactNode
  on?: boolean
  onClick?: () => void
  end?: ReactNode
}) {
  const words = (
    <>
      <span className="block truncate text-sm font-medium">{title}</span>
      {detail && (
        <span className="block truncate text-xs text-muted-foreground">
          {detail}
        </span>
      )}
    </>
  )
  return (
    <div
      className={cn(
        "relative flex shrink-0 items-center gap-3 rounded-2xl border px-3 py-2",
        onClick && "hover:bg-muted/50",
        on && "border-primary ring-1 ring-primary"
      )}
    >
      {icon && (
        <span className="grid size-8 shrink-0 place-items-center rounded-xl bg-muted text-muted-foreground [&_svg]:size-4">
          {icon}
        </span>
      )}
      {onClick ? (
        <button
          type="button"
          onClick={onClick}
          aria-pressed={on}
          className="min-w-0 flex-1 text-left outline-none after:absolute after:inset-0 after:rounded-2xl focus-visible:after:ring-2 focus-visible:after:ring-ring"
        >
          {words}
        </button>
      ) : (
        <span className="min-w-0 flex-1">{words}</span>
      )}
      {end && <span className="relative z-10 shrink-0">{end}</span>}
    </div>
  )
}

export function Field({
  label,
  children,
  className,
}: {
  label: string
  children: ReactNode
  className?: string
}) {
  return (
    <label
      className={cn("grid min-w-0 gap-1.5 text-sm font-medium", className)}
    >
      <span className="truncate">{label}</span>
      {children}
    </label>
  )
}

/**
 * What is typed, kept once left, for what was shown when the typing began: a press on another
 * object of the view chooses it before the field is left.
 */
function useTyped(keep: (text: string) => void) {
  const [text, setText] = useState<string | null>(null)
  const typed = useRef<{ text: string; keep: typeof keep } | null>(null)
  const type = (text: string) => {
    typed.current = { text, keep: typed.current?.keep ?? keep }
    setText(text)
  }
  const flush = useCallback(() => {
    const t = typed.current
    typed.current = null
    t?.keep(t.text)
  }, [])
  // The field may go before it is left: nothing chosen any more.
  useEffect(() => flush, [flush])
  const done = () => {
    flush()
    setText(null)
  }
  return { text, type, done }
}

/** A name, kept once left: an empty one comes back to the last. */
export function NameInput({
  value,
  onChange,
}: {
  value: string
  onChange: (v: string) => void
}) {
  const { text, type, done } = useTyped((text) => {
    const v = text.trim()
    if (v && v !== value) onChange(v)
  })
  return (
    <Input
      value={text ?? value}
      maxLength={60}
      onChange={(e) => type(e.target.value)}
      onBlur={done}
      onKeyDown={(e) => e.key === "Enter" && done()}
    />
  )
}

/** A length in metres, kept once left. */
export function MetresInput({
  value,
  min,
  max,
  onChange,
}: {
  value: number
  min: number
  max: number
  onChange: (v: number) => void
}) {
  const { text, type, done } = useTyped((text) => {
    const v = parseFloat(text.replace(",", "."))
    if (Number.isFinite(v)) onChange(Math.max(min, Math.min(max, v)))
  })
  return (
    <Input
      inputMode="decimal"
      value={text ?? number(value, 2)}
      onChange={(e) => type(e.target.value)}
      onBlur={done}
      onKeyDown={(e) => e.key === "Enter" && done()}
    />
  )
}

/** Does it once pressed, then on and on while held. */
function HoldButton({
  label,
  icon: Icon,
  onStep,
  className,
}: {
  label: string
  icon: LucideIcon
  onStep: () => void
  className?: string
}) {
  const step = useRef(onStep)
  const timer = useRef(0)
  useEffect(() => {
    step.current = onStep
  })
  useEffect(() => () => clearTimeout(timer.current), [])
  const hold = (wait: number) => {
    timer.current = window.setTimeout(() => {
      step.current()
      hold(90)
    }, wait)
  }
  const stop = () => clearTimeout(timer.current)
  return (
    <Button
      variant="outline"
      size="icon-lg"
      className={cn("touch-none", className)}
      aria-label={label}
      onPointerDown={(e) => {
        if (e.button) return
        e.currentTarget.setPointerCapture(e.pointerId)
        stop()
        step.current()
        hold(400)
      }}
      onPointerUp={stop}
      onPointerCancel={stop}
      onLostPointerCapture={stop}
      // From the keyboard only: the pointer did it already.
      onClick={(e) => !e.detail && step.current()}
    >
      <Icon />
    </Button>
  )
}

/** Four arrows: `right` and `near` (towards the eye) are -1, 0 or 1, as the view shows it. */
export function Move({
  onMove,
}: {
  onMove: (right: number, near: number) => void
}) {
  return (
    <div className="flex items-center gap-2 text-sm font-medium">
      <span className="flex-1">{t("Position")}</span>
      <div className="grid grid-cols-3 gap-1">
        <HoldButton
          label={t("Déplacer vers le fond")}
          icon={ArrowUp}
          onStep={() => onMove(0, -1)}
          className="col-start-2"
        />
        <HoldButton
          label={t("Déplacer à gauche")}
          icon={ArrowLeft}
          onStep={() => onMove(-1, 0)}
          className="col-start-1"
        />
        <HoldButton
          label={t("Déplacer vers l’avant")}
          icon={ArrowDown}
          onStep={() => onMove(0, 1)}
        />
        <HoldButton
          label={t("Déplacer à droite")}
          icon={ArrowRight}
          onStep={() => onMove(1, 0)}
        />
      </div>
    </div>
  )
}

/** Turns to the left or to the right: a click by one step, on and on while held. */
export function Turn({
  label,
  value,
  step,
  onChange,
}: {
  label: string
  value: number
  step: number
  onChange: (v: number) => void
}) {
  const go = (d: number) => onChange(turn(value + d * step))
  return (
    <div className="flex items-center gap-2 text-sm font-medium">
      <span className="flex-1">{label}</span>
      <HoldButton
        label={t("{name} : tourner à gauche", { name: label })}
        icon={RotateCcw}
        onStep={() => go(-1)}
      />
      <output className="tabular w-11 text-center">{number(value, 1)}°</output>
      <HoldButton
        label={t("{name} : tourner à droite", { name: label })}
        icon={RotateCw}
        onStep={() => go(1)}
      />
    </div>
  )
}

/** The square metres under a floor seen from above, far around what is drawn. */
export function Grid({
  x,
  y,
  w,
  h,
}: {
  x: number
  y: number
  w: number
  h: number
}) {
  const id = useId()
  return (
    <>
      <defs>
        <pattern id={id} width={1} height={1} patternUnits="userSpaceOnUse">
          <path
            d="M1 0H0V1"
            fill="none"
            stroke="var(--border)"
            strokeWidth={0.02}
          />
        </pattern>
      </defs>
      <rect
        x={x - 50}
        y={y - 50}
        width={w + 100}
        height={h + 100}
        fill={`url(#${id})`}
      />
    </>
  )
}
