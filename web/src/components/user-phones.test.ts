import { describe, expect, it } from "vitest"
import type { UserPhone } from "@/lib/api"
import { splitPhones } from "./user-phones"

const phone = (id: number, last_used_at: number): UserPhone => ({
  id,
  name: "Pixel (Android)",
  last_used_at,
  notifications: null,
  last_error: null,
  presence: null,
  address: null,
})

describe("splitPhones", () => {
  it("sets apart those unused for more than 30 days", () => {
    const now = 100 * 86400
    const { recent, old } = splitPhones(
      [phone(1, now), phone(2, now - 30 * 86400), phone(3, now - 31 * 86400)],
      now
    )
    expect(recent.map((p) => p.id)).toEqual([1, 2])
    expect(old.map((p) => p.id)).toEqual([3])
  })
})
