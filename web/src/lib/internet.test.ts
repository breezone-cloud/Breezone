import { describe, expect, it } from "vitest"
import type { DeviceView } from "@/lib/api"
import { internetDevices, outages } from "@/lib/internet"

const device = (d: Partial<DeviceView>) =>
  ({ source: "internet", source_id: 1, ...d }) as DeviceView

describe("the Internet connection", () => {
  it("finds its measures, never those of another connection", () => {
    const got = internetDevices([
      device({ id: 1, source: "hue", reference: "online" }),
      device({ id: 2, reference: "online" }),
      device({ id: 3, source_id: 9, reference: "download" }),
      device({ id: 4, node_id: 7, reference: "upload" }),
      device({ id: 5, reference: "response" }),
      device({ id: 6, source_id: 9, reference: "measure" }),
      device({ id: 7, reference: "measure" }),
    ])
    expect(got?.online?.id).toBe(2)
    expect(got?.response?.id).toBe(5)
    expect(got?.measure?.id).toBe(7)
    expect(got?.download).toBeUndefined()
    expect(got?.upload).toBeUndefined()
    expect(internetDevices([device({ source: "hue" })])).toBeNull()
  })
  it("joins the outages that follow each other", () => {
    expect(
      outages(
        [
          [0, 1],
          [900, 0.5],
          [1800, 0],
          [2700, 1],
          [3600, 0.9],
        ],
        900
      )
    ).toEqual([
      { from: 900, until: 2700 },
      { from: 3600, until: 4500 },
    ])
  })
})
