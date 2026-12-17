import { describe, expect, it } from "vitest"
import { isMutation, newActionKey, withRetry } from "./retry"

const answer = (status: number) => new Response(null, { status })
const noWait = () => Promise.resolve()

describe("withRetry", () => {
  it("sends again after a lost answer, then gives the answer", async () => {
    let calls = 0
    const res = await withRetry(
      async () => {
        calls++
        if (calls === 1) throw new TypeError("Failed to fetch")
        return answer(calls === 2 ? 503 : 200)
      },
      [1, 1],
      noWait
    )
    expect([calls, res.status]).toEqual([3, 200])
  })

  it("does not send a refused action again", async () => {
    let calls = 0
    const res = await withRetry(
      async () => (calls++, answer(422)),
      [1, 1],
      noWait
    )
    expect([calls, res.status]).toEqual([1, 422])
  })

  it("stops after the last try", async () => {
    let calls = 0
    await expect(
      withRetry(
        async () => {
          calls++
          throw new TypeError("Failed to fetch")
        },
        [1, 1],
        noWait
      )
    ).rejects.toThrow("Failed to fetch")
    expect(calls).toBe(3)
    const res = await withRetry(async () => answer(502), [1], noWait)
    expect(res.status).toBe(502)
  })
})

describe("action keys", () => {
  it("are new each time, and only for what changes something", () => {
    expect(newActionKey()).toMatch(/^[0-9a-f]{32}$/)
    expect(newActionKey()).not.toBe(newActionKey())
    expect(["POST", "put", "DELETE", "PATCH"].every(isMutation)).toBe(true)
    expect(isMutation("GET")).toBe(false)
  })
})
