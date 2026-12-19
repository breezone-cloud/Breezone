import { useSyncExternalStore } from "react"

/* Whether the ambience page shows its mixing table and its lights, or one player per deck: kept
 * by each browser, folded until asked. */
const KEY = "breezone.ambiance.table"
const listeners = new Set<() => void>()

function read(): boolean {
  try {
    return localStorage.getItem(KEY) === "1"
  } catch {
    return false
  }
}

export function setTableShown(on: boolean) {
  try {
    localStorage.setItem(KEY, on ? "1" : "0")
  } catch {
    // A browser that keeps nothing: shown until the page is left.
  }
  shown = on
  listeners.forEach((l) => l())
}

let shown = read()

export function useTableShown(): boolean {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l)
      return () => listeners.delete(l)
    },
    () => shown
  )
}
