import { describe, expect, it } from "vitest"
import type { ImportMissing } from "@/lib/import-home"
import { requestLink, requestText } from "@/lib/integration-request"

const missing = (n: number): ImportMissing => ({
  box_version: "2026.12.3",
  breezone: "0.20.0",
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

  it("stays short enough for a mail program", () => {
    const link = requestLink(missing(60), "ask@example.org")
    expect(link.length).toBeLessThanOrEqual(1900)
    expect(body(link)).toContain("made_up_0")
    expect(body(link)).not.toContain("Acme")
    // The one shown and copied keeps everything.
    expect(requestText(missing(60))).toContain("made_up_59")
  })
})
