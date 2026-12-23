import { describe, expect, it } from "vitest"
import type { DeviceView } from "@/lib/api"
import { HEATER_MODE_LABEL } from "@/components/heaters"
import { formatTemp, watts } from "@/lib/format"
import { look } from "./device-look"

const heater = (state: Record<string, unknown>) =>
  ({
    kind: "climate.heater",
    traits: ["climate.heater@1"],
    available: true,
    state,
  }) as unknown as DeviceView

describe("the line of a heater", () => {
  it("says its mode, with its temperature, else its power", () => {
    expect(look(heater({ mode: "comfort", power: 1000 }))).toMatchObject({
      text: HEATER_MODE_LABEL.comfort,
      value: watts(1000),
      tone: "text-heat",
    })
    expect(
      look(heater({ mode: "eco", room_temp: 19.5, power: 0 }))
    ).toMatchObject({ text: HEATER_MODE_LABEL.eco, value: formatTemp(19.5) })
  })

  it("is off only when its mode is off", () => {
    expect(look(heater({ mode: "off" }))).toMatchObject({
      text: HEATER_MODE_LABEL.off,
      tone: null,
    })
    expect(look(heater({})).text).toBeNull()
  })
})
