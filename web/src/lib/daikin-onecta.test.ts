import { describe, expect, it } from "vitest"

import { daikinAuthorizeUrl } from "./daikin-onecta"

describe("daikinAuthorizeUrl", () => {
  it("waits for the client id", () => {
    expect(daikinAuthorizeUrl({})).toBeNull()
    expect(daikinAuthorizeUrl({ client_id: " " })).toBeNull()
  })

  it("goes back to the address given to the application", () => {
    const back = (values: Record<string, string>) =>
      new URL(daikinAuthorizeUrl(values)!).searchParams
    const usual = back({ client_id: " a&b " })
    expect(usual.get("client_id")).toBe("a&b")
    expect(usual.get("redirect_uri")).toBe("https://192.0.2.1/breezone")
    expect(usual.get("scope")).toContain("offline_access")
    expect(
      back({ client_id: "a", redirect_uri: "https://home.example/x" }).get(
        "redirect_uri"
      )
    ).toBe("https://home.example/x")
  })
})
