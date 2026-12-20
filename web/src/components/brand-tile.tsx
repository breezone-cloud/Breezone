import type { ReactNode } from "react"

import { brandOf } from "@/lib/brand-logos"
import { cn } from "@/lib/utils"

/** Whether dark ink reads better than white on a colour (`#rrggbb`): its relative luminance. */
function pale(hex: string) {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = parseInt(hex.slice(i, i + 2), 16) / 255
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
  })
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.4
}

/**
 * The tile of a module or of an account: the logo of its brand on the brand's colour when Breezone
 * knows it, else `fallback` (its icon) on `tone`.
 */
export function BrandTile({
  id,
  fallback,
  tone,
  className,
  logoClassName = "size-5",
}: {
  /** The id of the module (or of the account, the same). */
  id: string | undefined
  fallback: ReactNode
  tone: string
  /** Its size and corners. */
  className: string
  logoClassName?: string
}) {
  const brand = brandOf(id)
  if (!brand) {
    return (
      <span className={cn("grid shrink-0 place-items-center", tone, className)}>
        {fallback}
      </span>
    )
  }
  return (
    <span
      className={cn(
        "grid shrink-0 place-items-center ring-1 ring-white/10 ring-inset",
        className
      )}
      style={{ background: brand.color }}
    >
      <svg
        viewBox="0 0 24 24"
        aria-hidden
        className={logoClassName}
        fill={pale(brand.color) ? "#141414" : "#ffffff"}
      >
        <path d={brand.path} />
      </svg>
    </span>
  )
}
