import { expect, test } from "vitest"
import { fullAddress, phoneAddress } from "@/lib/server-address"

test("an address typed without https:// is completed", () => {
  expect(fullAddress(" maison.example.org/ ")).toBe(
    "https://maison.example.org"
  )
  expect(fullAddress("http://192.168.1.20:8427")).toBe(
    "http://192.168.1.20:8427"
  )
  expect(fullAddress("  ")).toBe("")
})

test("a phone is given an address it reaches", () => {
  const lan_url = "http://192.168.1.20:8427"
  const page = "http://127.0.0.1:8427"
  expect(phoneAddress({ public_url: "https://a.org", lan_url }, page)).toBe(
    "https://a.org"
  )
  expect(phoneAddress({ public_url: null, lan_url }, page)).toBe(lan_url)
  expect(phoneAddress({ lan_url }, "http://nas.local:8427")).toBe(
    "http://nas.local:8427"
  )
  expect(phoneAddress({}, page)).toBe(page)
})
