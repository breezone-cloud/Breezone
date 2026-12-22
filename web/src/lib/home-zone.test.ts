import { describe, expect, it } from "vitest"
import { HOME_RADIUS, zoneAround } from "@/lib/home-zone"

describe("the zone around the home", () => {
  it("is a closed circle of its radius", () => {
    const at = { latitude: 45.9, longitude: 6.13 }
    const shape = zoneAround(at).features[0].geometry
    if (shape.type !== "Polygon") throw new Error(shape.type)
    const ring = shape.coordinates[0]
    expect(ring[0]).toEqual(ring.at(-1))
    for (const [lon, lat] of ring) {
      const y = (lat - at.latitude) * 111_320
      const x =
        (lon - at.longitude) * 111_320 * Math.cos((at.latitude * Math.PI) / 180)
      expect(Math.hypot(x, y)).toBeCloseTo(HOME_RADIUS, 3)
    }
  })

  it("is nowhere before the home is placed", () => {
    expect(zoneAround(null).features).toEqual([])
  })
})
