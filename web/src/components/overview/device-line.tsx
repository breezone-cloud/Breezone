import { useState } from "react"
import { Link } from "react-router"
import { useQuery } from "@tanstack/react-query"
import { ChevronRight } from "lucide-react"
import { api, type DeviceView } from "@/lib/api"
import { deviceType, DeviceTypeIcon } from "@/lib/device-icons"
import { cn } from "@/lib/utils"
import { fieldFormat, Sparkline } from "@/components/sparkline"
import { look, ownPage } from "./device-look"
import { DeviceSheet } from "./device-sheet"

/** A small picture of a shutter: its slats cover what is closed. */
function ShutterGlyph({ position }: { position: number | null }) {
  const closed =
    position === null ? 0.5 : 1 - Math.min(100, Math.max(0, position)) / 100
  const slats = Math.round(closed * 5)
  return (
    <svg viewBox="0 0 16 16" className="size-4 shrink-0" aria-hidden>
      <rect
        x="1.5"
        y="1.5"
        width="13"
        height="13"
        rx="3"
        fill="none"
        stroke="currentColor"
        strokeOpacity="0.5"
      />
      {Array.from({ length: slats }, (_, i) => (
        <rect
          key={i}
          x="3"
          y={3 + i * 2.2}
          width="10"
          height="1.4"
          rx="0.5"
          fill="currentColor"
        />
      ))}
    </svg>
  )
}

/** A device on a line of a card: what it is now, and its curve when the card shows one. Its name
 * opens its detail (the page of a zone or a camera). */
export function DeviceLine({ d, curve }: { d: DeviceView; curve?: string }) {
  const catalog = useQuery({
    queryKey: ["traits"],
    queryFn: api.traits,
    staleTime: Infinity,
  })
  const { text, value, tone, shutter } = look(d, catalog.data)
  const history = useQuery({
    queryKey: ["device-history", d.id, 24],
    queryFn: () => api.deviceHistory(d.id, 24, 96),
    enabled: curve !== undefined,
    refetchInterval: 5 * 60_000,
  })
  const [open, setOpen] = useState(false)
  const page = ownPage(d)
  // The whole line is the target of its name.
  const target =
    "truncate text-left after:absolute after:inset-0 after:rounded-xl focus-visible:outline-none focus-visible:after:ring-2 focus-visible:after:ring-ring"
  const points = curve ? (history.data?.series[curve] ?? []) : []
  return (
    <div className="group relative flex items-center gap-3 border-t border-border/60 py-3 first:border-t-0">
      <span className={cn("shrink-0", tone ?? "text-muted-foreground")}>
        {shutter !== undefined ? (
          <ShutterGlyph position={shutter} />
        ) : (
          <DeviceTypeIcon of={deviceType(d)} className="size-4" aria-hidden />
        )}
      </span>
      <span className="min-w-0 flex-1 truncate">
        {page ? (
          <Link to={page} className={cn(target, "group-hover:underline")}>
            {d.name}
          </Link>
        ) : (
          <button
            type="button"
            className={cn(target, "group-hover:underline")}
            onClick={() => setOpen(true)}
          >
            {d.name}
          </button>
        )}
        {text && <span className="text-muted-foreground"> · {text}</span>}
      </span>
      {points.length > 1 && (
        <Sparkline
          points={points}
          format={fieldFormat(curve ?? "")}
          className="relative z-10 h-6 w-20 shrink-0 text-primary"
        />
      )}
      {value && (
        <span className="tabular shrink-0 text-sm text-muted-foreground">
          {value}
        </span>
      )}
      <ChevronRight
        className="size-4 shrink-0 text-muted-foreground"
        aria-hidden
      />
      {open && <DeviceSheet d={d} onClose={() => setOpen(false)} />}
    </div>
  )
}
