import { describe, expect, it } from "vitest"
import { rectangle } from "./home-plan"
import { inLine } from "./straight-walls"

describe("the faces of one wall", () => {
  it("are on one line from one room to the next", () => {
    const long = rectangle(0, 0, 5, 4)
    const next = rectangle(5.1, 0.02, 8, 3.98)
    expect(inLine([next, long])).toEqual([rectangle(5.1, 0, 8, 4), long])
  })

  it("stay apart further along, further away, or on the other side", () => {
    const far = [rectangle(0, 0, 5, 4), rectangle(6, 0.02, 9, 3.98)]
    expect(inLine(far)).toEqual(far)
    const step = [rectangle(0, 0, 5, 4), rectangle(5.1, 0.05, 8, 3.95)]
    expect(inLine(step)).toEqual(step)
    const thin = [rectangle(0, 0, 5, 4), rectangle(0, 4.03, 5, 8)]
    expect(inLine(thin)).toEqual(thin)
  })
})
