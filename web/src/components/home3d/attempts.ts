/**
 * Makes each thing once at a time, and gives up on one that failed too often until the page is
 * loaded again. One that was made may be made again: the plan may come back to what it was.
 */
export function attempts(most: number) {
  const going = new Set<string>()
  const failed = new Map<string, number>()
  /** `true` when it failed and is worth another try. */
  return async (key: string, make: () => Promise<void>): Promise<boolean> => {
    const before = failed.get(key) ?? 0
    if (going.has(key) || before >= most) return false
    going.add(key)
    try {
      await make()
      failed.delete(key)
      return false
    } catch (e) {
      console.warn(key, e)
      failed.set(key, before + 1)
      return before + 1 < most
    } finally {
      going.delete(key)
    }
  }
}
