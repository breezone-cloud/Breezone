import type { FeatureCollection } from "geojson"
import type { Point } from "@/lib/api"

/** Metres around the home where an iPhone is home (`RADIUS` of the app, PhoneHome.ios.kt). */
export const HOME_RADIUS = 150

/** The circle of the zone around a point, as MapLibre draws it (nothing without a point). */
export function zoneAround(at: Point | null): FeatureCollection {
  if (!at) return { type: "FeatureCollection", features: [] }
  const lat = HOME_RADIUS / 111_320
  const lon = lat / Math.cos((at.latitude * Math.PI) / 180)
  const ring = Array.from({ length: 65 }, (_, i) => {
    const a = (i % 64) * (Math.PI / 32)
    return [at.longitude + lon * Math.cos(a), at.latitude + lat * Math.sin(a)]
  })
  return {
    type: "FeatureCollection",
    features: [
      {
        type: "Feature",
        properties: {},
        geometry: { type: "Polygon", coordinates: [ring] },
      },
    ],
  }
}
