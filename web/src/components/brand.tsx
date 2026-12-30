import { Wind } from "lucide-react"
import { cn } from "@/lib/utils"

export function BrandMark({ className }: { className?: string }) {
  return (
    <span
      className={cn(
        "relative inline-flex size-9 items-center justify-center rounded-2xl text-primary-foreground shadow-lg",
        "bg-[conic-gradient(from_200deg,var(--cool),var(--primary),var(--heat),var(--cool))]",
        className
      )}
    >
      <Wind className="size-5 drop-shadow" strokeWidth={2.4} />
    </span>
  )
}

export function Brand({ className }: { className?: string }) {
  return (
    <span className={cn("inline-flex items-center gap-2.5", className)}>
      <BrandMark />
      <span className="font-heading text-lg font-semibold tracking-tight">
        Bree<span className="text-primary">zone</span>
      </span>
    </span>
  )
}

/** The gusts of the logo (the "wind" of Lucide), each on its own so that one blows after the other. */
const GUSTS = [
  "M9.8 4.4A2 2 0 1 1 11 8H2",
  "M17.5 8a2.5 2.5 0 1 1 2 4H2",
  "M12.8 19.6A2 2 0 1 0 14 16H2",
]

/** The logo at work, over what takes a while. */
export function BrandLoader({
  label,
  className,
}: {
  label: string
  className?: string
}) {
  return (
    <div
      role="status"
      className={cn(
        "grid place-content-center justify-items-center gap-5 text-sm text-muted-foreground",
        className
      )}
    >
      <span className="relative grid size-20 place-items-center" aria-hidden>
        <span className="fz-load-halo absolute inset-0 rounded-full bg-primary/40 blur-xl" />
        <span className="relative size-full overflow-hidden rounded-full text-primary-foreground shadow-lg">
          <span className="fz-load-turn absolute inset-0 rounded-full bg-[conic-gradient(from_200deg,var(--cool),var(--primary),var(--heat),var(--cool))]" />
          {GUSTS.map((d, i) => (
            <svg
              key={d}
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth={2.4}
              strokeLinecap="round"
              strokeLinejoin="round"
              className="fz-load-gust absolute inset-0 m-auto size-11 drop-shadow"
              style={{ animationDelay: `${i * 0.18}s` }}
            >
              <path d={d} />
            </svg>
          ))}
        </span>
      </span>
      {label}
    </div>
  )
}
