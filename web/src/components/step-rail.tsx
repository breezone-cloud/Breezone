import { Check } from "lucide-react"
import { cn } from "@/lib/utils"

/** The steps of a guided page, at its left: done, current, to come. */
export function StepRail({
  steps,
  step,
}: {
  steps: { label: string; note?: string }[]
  step: number
}) {
  return (
    <ol className="flex flex-col gap-1">
      {steps.map(({ label, note }, i) => {
        const done = i < step
        const current = i === step
        return (
          <li
            key={label}
            className={cn(
              "flex items-center gap-2.5 py-2 text-sm",
              i > step && "text-muted-foreground"
            )}
            aria-current={current ? "step" : undefined}
          >
            <span
              className={cn(
                "inline-flex size-6.5 flex-none items-center justify-center rounded-full border-2 text-xs font-semibold",
                done && "border-success bg-success text-background",
                current && "border-primary text-primary",
                !done && !current && "border-input"
              )}
            >
              {done ? <Check className="size-3.5" strokeWidth={3} /> : i + 1}
            </span>
            <span className={cn(current && "font-semibold")}>
              {label}
              {note && (
                <span className="block text-xs font-normal text-muted-foreground">
                  {note}
                </span>
              )}
            </span>
          </li>
        )
      })}
    </ol>
  )
}
