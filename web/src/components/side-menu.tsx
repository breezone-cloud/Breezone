import type { ReactNode } from "react"
import { cn } from "@/lib/utils"

/** A menu on the side of a page of the settings, above it on a phone. */
export function SideMenu({
  label,
  menu,
  children,
}: {
  label: string
  menu: ReactNode
  children: ReactNode
}) {
  return (
    <div className="grid items-start gap-5 md:grid-cols-[220px_minmax(0,1fr)]">
      <nav
        aria-label={label}
        className="flex gap-1 overflow-x-auto rounded-3xl border bg-card p-2 md:flex-col md:overflow-visible"
      >
        {menu}
      </nav>
      <div className="grid min-w-0 gap-5">{children}</div>
    </div>
  )
}

export function SideMenuItem({
  active,
  icon,
  name,
  dot,
  onClick,
}: {
  active: boolean
  icon: ReactNode
  name: string
  /** The colour of the state shown at the end, if any. */
  dot?: string | null
  onClick: () => void
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-current={active ? "page" : undefined}
      className={cn(
        "flex shrink-0 items-center gap-2.5 rounded-xl px-3 py-2.5 text-left text-sm font-medium text-muted-foreground transition-colors hover:bg-muted/60 hover:text-foreground md:w-full",
        active && "bg-muted text-foreground"
      )}
    >
      {icon}
      <span className="min-w-0 flex-1 truncate">{name}</span>
      {dot && <span className={cn("size-2 shrink-0 rounded-full", dot)} />}
    </button>
  )
}
