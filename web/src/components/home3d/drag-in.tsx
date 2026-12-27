import { useRef, useState, type ReactNode } from "react"
import { createPortal } from "react-dom"

type Start = { x: number; y: number }

/**
 * Something of a list brought into the view: dragged with the pointer, or a simple press
 * (`onPress`, also from the keyboard) that lets the page choose the place.
 */
export function DragIn({
  ghost,
  onDrop,
  onPress,
  label,
  className,
  children,
}: {
  /** What follows the pointer. */
  ghost: ReactNode
  onDrop: (clientX: number, clientY: number) => void
  onPress: () => void
  label: string
  className?: string
  children: ReactNode
}) {
  const start = useRef<Start | null>(null)
  const [at, setAt] = useState<Start | null>(null)
  const stop = () => {
    start.current = null
    setAt(null)
  }
  return (
    <button
      type="button"
      title={label}
      className={className}
      // The list still scrolls with a finger.
      style={{ touchAction: "pan-y" }}
      onPointerDown={(e) => {
        if (e.button) return
        start.current = { x: e.clientX, y: e.clientY }
        e.currentTarget.setPointerCapture(e.pointerId)
      }}
      onPointerMove={(e) => {
        const from = start.current
        if (!from) return
        if (at || Math.hypot(e.clientX - from.x, e.clientY - from.y) > 6)
          setAt({ x: e.clientX, y: e.clientY })
      }}
      onPointerUp={(e) => {
        const pressed = start.current && !at
        const dropped = at
        stop()
        if (dropped) onDrop(e.clientX, e.clientY)
        else if (pressed) onPress()
      }}
      onPointerCancel={stop}
      // From the keyboard: the pointer went through the handlers above.
      onClick={(e) => !e.detail && onPress()}
    >
      {children}
      {at &&
        createPortal(
          <span
            className="pointer-events-none fixed z-50 -translate-x-1/2 -translate-y-1/2"
            style={{ left: at.x, top: at.y }}
          >
            {ghost}
          </span>,
          document.body
        )}
    </button>
  )
}
