// A page open since before an update asks for files that are gone (their names change with each
// version): it is loaded again, once.

const KEY = "breezone:reloaded-at"
/** Failing again within this delay, the reload did not help. */
const AGAIN_MS = 30_000

/** Whether this error is a file of the app that could not be loaded, in the words of each browser. */
export const isMissingFile = (e: unknown) =>
  e instanceof Error &&
  /dynamically imported module|importing a module script|preload css/i.test(
    e.message
  )

/** Loads the page again; false when it was just done. */
export function reloadOnce(
  reload = () => window.location.reload(),
  now = Date.now()
) {
  try {
    if (now - Number(sessionStorage.getItem(KEY) ?? 0) < AGAIN_MS) return false
    sessionStorage.setItem(KEY, String(now))
  } catch {
    // Without storage, it could reload for ever.
    return false
  }
  reload()
  return true
}
