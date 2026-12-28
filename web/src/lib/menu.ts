import type { MenuItem } from "@/lib/api"

/** The sections hidden until the menu says otherwise (the same in the app, `Menu.kt`). */
const OFF = new Set(["home_3d"])

/**
 * The menu of an installation in full: the entries arranged, then each section not listed there
 * (one its devices give since, one of a newer version) after the one it usually follows.
 */
export function wholeMenu(kept: MenuItem[], known: string[]): MenuItem[] {
  const all = [...kept]
  known.forEach((id, i) => {
    if (all.some((x) => x.id === id)) return
    const before = known
      .slice(0, i)
      .reverse()
      .map((k) => all.findIndex((x) => x.id === k))
      .find((at) => at >= 0)
    all.splice((before ?? -1) + 1, 0, { id, hidden: OFF.has(id) })
  })
  return all
}

/** The entries with one of them dropped at the place of another. */
export function movedEntry(
  items: MenuItem[],
  id: string,
  over: string
): MenuItem[] {
  const from = items.findIndex((x) => x.id === id)
  const to = items.findIndex((x) => x.id === over)
  if (from < 0 || to < 0 || from === to) return items
  const rest = items.filter((x) => x.id !== id)
  rest.splice(to, 0, items[from])
  return rest
}
