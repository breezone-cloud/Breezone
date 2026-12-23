import { describe, expect, it } from "vitest"
import { fitScale, SMALLEST } from "./fit-text"

describe("fitScale", () => {
  it("keeps the size of a text that holds", () => {
    expect(fitScale(100, 100)).toEqual({ scale: 1, wrap: false })
  })
  it("makes a long text smaller, just enough", () => {
    const { scale, wrap } = fitScale(120, 100)
    expect(wrap).toBe(false)
    expect(120 * scale).toBeLessThanOrEqual(100)
    expect(120 * scale).toBeGreaterThan(97)
  })
  it("wraps rather than going below the smallest size", () => {
    expect(fitScale(300, 100)).toEqual({ scale: SMALLEST, wrap: true })
  })
  it("leaves a text that is not on screen as it is", () => {
    expect(fitScale(100, 0)).toEqual({ scale: 1, wrap: false })
  })
})
