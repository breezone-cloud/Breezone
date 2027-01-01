import { expect, it } from "vitest"
import * as THREE from "three"
import { skyKind, sunBeside, sunFrom, wet } from "./sky"

it("whitens the ground even seen through, not the glass", () => {
  const painted = (ground: boolean) => {
    const m = new THREE.MeshStandardMaterial({ color: "#336633" })
    m.transparent = true
    if (ground) m.userData.ground = true
    return new THREE.Mesh(new THREE.BufferGeometry(), m)
  }
  const [lawn, glass] = [painted(true), painted(false)]
  const dry = lawn.material.color.getHex()
  for (const o of [lawn, glass]) wet(o, "snow")
  expect(lawn.material.color.getHex()).not.toBe(dry)
  expect(glass.material.color.getHex()).toBe(dry)
  wet(lawn, "clear")
  expect(lawn.material.color.getHex()).toBe(dry)
})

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

it("lights the side looked at, from wherever it is", () => {
  for (const around of [0, 0.62, Math.PI / 2, Math.PI, -2]) {
    const [x, y, z] = sunBeside(around)
    expect(y).toBeGreaterThan(0)
    const facing = x * Math.sin(around) + z * Math.cos(around)
    expect(facing / Math.hypot(x, y, z)).toBeGreaterThan(0.45)
  }
})
