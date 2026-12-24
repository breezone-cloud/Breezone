import { expect, test } from "vitest"
import { sameAddition } from "./adding"

test("an addition is told apart by its module, its address and its device", () => {
  const nas = { driver: "synology_dsm", host: "192.168.1.20" }
  expect(sameAddition(nas, { ...nas, device_id: null })).toBe(true)
  expect(sameAddition(nas, { ...nas, host: "192.168.1.21" })).toBe(false)
  expect(sameAddition(nas, { ...nas, driver: "shelly" })).toBe(false)
  expect(sameAddition(nas, { ...nas, device_id: "2" })).toBe(false)
})
