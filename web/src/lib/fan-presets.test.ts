import { expect, it } from "vitest"

import { presetLabel } from "@/lib/fan-presets"

it("names the known presets, leaves the words of the device", () => {
  expect(presetLabel("night")).toBe("Night")
  expect(presetLabel("speed_3")).toBe("Speed 3")
  expect(presetLabel("Straight Wind")).toBe("Straight Wind")
  expect(presetLabel("constructor")).toBe("constructor")
})
