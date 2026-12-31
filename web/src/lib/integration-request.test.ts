import { describe, expect, it } from "vitest"
import type { ImportMissing } from "@/lib/import-home"
import {
  isShortened,
  requestLink,
  requestText,
} from "@/lib/integration-request"

const missing = (n: number): ImportMissing => ({
  source: "homeassistant",
  box_version: "2026.12.3",
  breezone: "0.20.0",
  system: "linux aarch64",
  known: [
    {
      domain: "tuya_local",
      module: "tuya",
      version: "1.4.0",
      devices: 12,
      status: "reconnect",
    },
    {
      domain: "zha",
      module: null,
      version: null,
      devices: 3,
      status: "radio",
    },
  ],
  modules: [{ id: "met", version: "1.0.1" }],
  totals: {
    rooms: 6,
    devices: 58,
    scenes: 0,
    scenes_understood: 0,
    automations: 3,
    automations_understood: 1,
  },
  integrations: Array.from({ length: n }, (_, i) => ({
    domain: `made_up_${i}`,
    devices: i + 1,
    models: ["Acme & Co M1", "Acme M2"],
  })),
})
const body = (link: string) => new URL(link).searchParams.get("body") ?? ""

describe("the request of integrations", () => {
  it("carries the brands and the models, whole", () => {
    const link = requestLink(missing(1), "ask@example.org")
    expect(link.startsWith("mailto:ask@example.org?subject=")).toBe(true)
    expect(body(link).replaceAll("\r\n", "\n")).toBe(requestText(missing(1)))
    expect(body(link)).toContain("Made up 0 (made_up_0)")
    expect(body(link)).toContain("Acme & Co M1, Acme M2")
  })

  it("tells the versions and what the home has", () => {
    const text = requestText(missing(1))
    expect(text).toContain("0.20.0 · linux aarch64")
    expect(text).toContain("Home Assistant : 2026.12.3")
    expect(requestText({ ...missing(1), source: "jeedom" })).toContain(
      "Jeedom : 2026.12.3"
    )
    expect(text).toContain("- tuya_local : tuya 1.4.0, 12")
    expect(text).toContain("- zha : ")
    expect(text).toContain("met 1.0.1")
    expect(text).toContain("1/3")
    expect(isShortened(missing(1), "ask@example.org")).toBe(false)
  })

  it("gives up the other modules first when it is too long", () => {
    const m = missing(1)
    m.modules = Array.from({ length: 98 }, (_, i) => ({
      id: `module_${i}`,
      version: "1.0.0",
    }))
    const sent = body(requestLink(m, "ask@example.org"))
    expect(sent).not.toContain("module_1 ")
    expect(sent).toContain("tuya 1.4.0")
    expect(isShortened(m, "ask@example.org")).toBe(true)
  })

  it("stays short enough for a mail program", () => {
    const link = requestLink(missing(60), "ask@example.org")
    expect(link.length).toBeLessThanOrEqual(1900)
    expect(body(link)).toContain("made_up_0")
    expect(body(link)).not.toContain("Acme")
    // The one shown and copied keeps everything.
    expect(requestText(missing(60))).toContain("made_up_59")
  })
})
