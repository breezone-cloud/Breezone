import { describe, expect, it } from "vitest"

import { nestAuthorizeUrl } from "./nest"

describe("nestAuthorizeUrl", () => {
  it("waits for the project and the client id", () => {
    expect(nestAuthorizeUrl({ client_id: "a" })).toBeNull()
    expect(nestAuthorizeUrl({ client_id: " ", project_id: "p" })).toBeNull()
  })

  it("asks for an access that lasts, for that project", () => {
    const url = new URL(
      nestAuthorizeUrl({ client_id: " a&b ", project_id: " p-1 " })!
    )
    expect(url.pathname).toBe("/partnerconnections/p-1/auth")
    expect(url.searchParams.get("client_id")).toBe("a&b")
    expect(url.searchParams.get("access_type")).toBe("offline")
    expect(url.searchParams.get("redirect_uri")).toBe("https://www.google.com")
  })
})
