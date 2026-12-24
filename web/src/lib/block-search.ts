import { plain } from "@/lib/module-catalog"

/** The blocks that hold every word searched, in their name or that of their section. */
export function searchBlocks<E extends { label: string; group: string }>(
  entries: E[],
  query: string
): E[] {
  const words = plain(query).split(/\s+/).filter(Boolean)
  if (words.length === 0) return entries
  return entries.filter((e) => {
    const text = plain(`${e.label} ${e.group}`)
    return words.every((w) => text.includes(w))
  })
}
