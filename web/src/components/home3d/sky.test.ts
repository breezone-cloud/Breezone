import { expect, it } from "vitest"
import { skyKind, sunFrom } from "./sky"

it("tells what a weather code shows", () => {
  const codes = [0, 2, 3, 45, 55, 63, 81, 73, 86, 95, null]
  expect(codes.map(skyKind)).toEqual([
    "clear",
    "clouds",
    "overcast",
    "fog",
    "rain",
    "rain",
    "rain",
    "snow",
    "snow",
    "rain",
    "clear",
  ])
})

it("puts the sun where it is", () => {
  // The north at the back of the plan: the morning sun comes from the right.
  const [x, y, z] = sunFrom({ azimuth: 90, elevation: 30 }, 0)!
  expect(x).toBeGreaterThan(0.8)
  expect(y).toBeCloseTo(0.5)
  expect(z).toBeCloseTo(0)
  // At noon, from the front; with the north to the right, from the left.
  expect(sunFrom({ azimuth: 180, elevation: 0 }, 0)![2]).toBeGreaterThan(0.9)
  expect(sunFrom({ azimuth: 180, elevation: 0 }, 90)![0]).toBeLessThan(-0.9)
  expect(sunFrom({ azimuth: 300, elevation: -5 }, 0)).toBeNull()
})
