import { describe, expect, it } from "vitest"
import { deviceType, givesPage, hasTrait, TYPES } from "@/lib/device-icons"
import { KINDS } from "@/lib/traits.generated"

describe("device types", () => {
  it("follow the kinds of contracts/ui.json, in their order", () => {
    expect(TYPES.map((t) => t.id)).toEqual([...KINDS])
  })

  it("keep their page when a trait moves to a new version", () => {
    const lamp = { traits: ["light@2"] }
    expect(hasTrait(lamp, "light")).toBe(true)
    expect(givesPage([lamp], "lights")).toBe(true)
    expect(givesPage([lamp], "shutters")).toBe(false)
    expect(deviceType({ kind: "x", traits: ["cover.position@2"] }).id).toBe(
      "shutter"
    )
  })

  it("give no page without devices", () => {
    expect(givesPage(undefined, "lights")).toBe(false)
    expect(givesPage([], "cameras")).toBe(false)
  })
})
