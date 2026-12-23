import { useLayoutEffect, useRef } from "react"
import { cn } from "cn"
import { fitScale } from "@/lib/fit-text"

/** A name that gets smaller when it does not hold on its line, then goes on two lines. */
export function FitText({
  as: Tag = "div",
  className,
  children,
}: {
  as?: "div" | "span" | "b" | "h3"
  className?: string
  children: string
}) {
  const ref = useRef<HTMLElement>(null)
  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const fit = () => {
      el.style.fontSize = ""
      el.style.whiteSpace = "nowrap"
      const { scale, wrap } = fitScale(el.scrollWidth, el.clientWidth)
      if (scale < 1)
        el.style.fontSize = `${parseFloat(getComputedStyle(el).fontSize) * scale}px`
      el.style.whiteSpace = wrap ? "normal" : "nowrap"
    }
    fit()
    const seen = new ResizeObserver(fit)
    // The width comes from the parents: the text itself gets narrower with its size.
    let parent = el.parentElement
    for (let i = 0; parent && i < 4; i++, parent = parent.parentElement)
      seen.observe(parent)
    let gone = false
    void document.fonts?.ready.then(() => !gone && fit())
    return () => {
      gone = true
      seen.disconnect()
    }
  }, [children])
  return (
    <Tag
      ref={ref as React.RefObject<never>}
      title={children}
      className={cn("line-clamp-2 min-w-0 break-words", className)}
    >
      {children}
    </Tag>
  )
}
