import { describe, expect, it } from "vitest"
import { isMeasure } from "@/components/automations/fields"
import type { TraitField } from "@/lib/api"

const field = (name: string): TraitField => ({
  name,
  type: "integer",
  history: false,
  label: { fr: name, en: name, es: name },
})

describe("isMeasure", () => {
  it("offers the times of a calendar although they keep no history", () => {
    expect(isMeasure("calendar.agenda", field("next_in"))).toBe(true)
    expect(isMeasure("calendar.day", field("days_to_school_holiday"))).toBe(
      true
    )
  })
  it("leaves the settings of a device out", () => {
    expect(isMeasure("ev.charger", field("limit_max"))).toBe(false)
  })
})
