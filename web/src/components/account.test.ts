import { describe, expect, it } from "vitest"
import type { AccountView, ModuleView } from "@/lib/api"
import { kindOf } from "./account"

const label = (l: string) => ({ fr: l, en: l, es: l })

describe("kindOf", () => {
  it("takes the form of a known account from its manifest, choices included", () => {
    const modules = [
      {
        id: "hyundai_kia",
        manifest: {
          name: label("Hyundai, Kia"),
          config: [
            {
              name: "brand",
              type: "string",
              label: label("Marque"),
              choices: [{ value: "kia", label: label("Kia") }],
            },
            {
              name: "pin",
              type: "password",
              optional: true,
              label: label("PIN"),
            },
          ],
        },
      },
    ] as unknown as ModuleView[]
    const kind = kindOf({ kind: "hyundai_kia" } as AccountView, modules)
    expect(kind.steps).toHaveLength(1)
    expect(kind.fields).toMatchObject([
      { name: "brand", choices: [{ value: "kia", label: "Kia" }] },
      { name: "pin", secret: true, optional: true },
    ])
  })
})
