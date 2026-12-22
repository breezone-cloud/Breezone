import { describe, expect, it } from "vitest"
import { sensorText } from "./sensors"

describe("sensorText", () => {
  it("writes a generic measure with its unit", () => {
    expect(sensorText({ value: 4.26, unit: "ms" })).toMatch(/^4[.,]3 ms$/)
    expect(sensorText({ value: 0, unit: "Mbit/s" })).toBe("0 Mbit/s")
    expect(sensorText({ value: 12 })).toBe("12")
  })

  it("says nothing of a measure not made yet", () => {
    expect(sensorText({ value: null, unit: "Mbit/s" })).toBeNull()
  })

  it("writes a known word, and leaves an unknown one out", () => {
    expect(sensorText({ code: "yes" })).toBeTruthy()
    expect(sensorText({ code: "yes" })).not.toBe(sensorText({ code: "no" }))
    expect(sensorText({ code: "a-later-word" })).toBeNull()
    expect(sensorText({ text: "Beau temps" })).toBe("Beau temps")
  })

  it("still writes the other sensors", () => {
    expect(sensorText({ temperature: 20.5, humidity: 45 })).toMatch(
      /^20[.,]5 °C · 45 %$/
    )
  })
})
