import { describe, expect, it, vi } from "vitest"
import { attempts } from "./attempts"

describe("attempts", () => {
  it("makes again what was made, once at a time", async () => {
    const attempt = attempts(3)
    const make = vi.fn(async () => {})
    await Promise.all([attempt("a", make), attempt("a", make)])
    expect(make).toHaveBeenCalledTimes(1)
    expect(await attempt("a", make)).toBe(false)
    expect(make).toHaveBeenCalledTimes(2)
  })

  it("tries again after a failure, but not forever", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {})
    const attempt = attempts(2)
    const make = vi.fn(async () => {
      throw new Error("offline")
    })
    expect(await attempt("a", make)).toBe(true)
    expect(await attempt("a", make)).toBe(false)
    expect(await attempt("a", make)).toBe(false)
    expect(make).toHaveBeenCalledTimes(2)
  })
})
