import { cn } from "cn"

/**
 * Cards in one to three columns, by the width of the grid and not of the window: the same cards
 * fill a page or half of the overview. `fill`: they take the height left in a flex column.
 */
export function CardGrid({
  className,
  fill = false,
  children,
}: {
  className?: string
  fill?: boolean
  children: React.ReactNode
}) {
  return (
    <div className={cn("@container min-w-0", fill && "grid flex-1")}>
      <div
        className={cn(
          "grid grid-cols-1 gap-3 @lg:grid-cols-2 @4xl:grid-cols-3",
          className
        )}
      >
        {children}
      </div>
    </div>
  )
}
