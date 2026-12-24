import { beforeEach, describe, expect, it, vi } from "vitest"
import { isMissingFile, reloadOnce } from "@/lib/stale-page"

describe("a page older than the server", () => {
  beforeEach(() => sessionStorage.clear())

  it("knows a missing file in each browser", () => {
    for (const said of [
      "error loading dynamically imported module: http://x/assets/a.js",
      "Failed to fetch dynamically imported module: http://x/assets/a.js",
      "Importing a module script failed.",
      "Unable to preload CSS for /assets/a.css",
    ])
      expect(isMissingFile(new TypeError(said))).toBe(true)
    expect(isMissingFile(new TypeError("x is undefined"))).toBe(false)
  })

  it("reloads once, not for ever", () => {
    const reload = vi.fn()
    expect(reloadOnce(reload, 1_000_000)).toBe(true)
    expect(reloadOnce(reload, 1_005_000)).toBe(false)
    expect(reloadOnce(reload, 1_100_000)).toBe(true)
    expect(reload).toHaveBeenCalledTimes(2)
  })
})
