import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { QueryClient, QueryObserver } from "@tanstack/react-query"
import { ApiError, clearTokens, storeTokens, type TokenPair } from "@/lib/api"
import { keepAnswers, keptAnswer, type Storage } from "@/lib/kept-answers"

const DAY = 24 * 3_600_000

/** What stays in the browser from one page to the next. */
function disk() {
  const held: { value: unknown } = { value: undefined }
  const storage: Storage = {
    read: async () => structuredClone(held.value),
    write: async (value) => void (held.value = structuredClone(value)),
    erase: async () => void (held.value = undefined),
  }
  return { held, storage }
}

const signIn = (id: number) =>
  storeTokens({
    access_token: "a",
    refresh_token: `r${id}`,
    expires_in: 900,
    user: { id, username: `user${id}`, role: "admin" },
  } as TokenPair)

const stops: (() => void)[] = []
/** A page opened: its cache, with what was kept. */
async function open(storage: Storage, build = "1") {
  const client = new QueryClient({
    defaultOptions: { queries: { retry: false } },
  })
  stops.push(await keepAnswers(client, storage, build))
  return client
}
/** Time enough for the answers to be written. */
const wait = () => vi.advanceTimersByTimeAsync(61_000)

beforeEach(() => {
  vi.useFakeTimers()
  signIn(1)
})
afterEach(() => {
  stops.splice(0).forEach((stop) => stop())
  clearTokens()
  vi.useRealTimers()
})

describe("the answers kept from one visit to the next", () => {
  it("come back at once, and are asked again whatever their trust", async () => {
    const { storage } = disk()
    const before = await open(storage)
    before.setQueryData(["rooms"], ["Salon"])
    await wait()

    const after = await open(storage)
    expect(after.getQueryData(["rooms"])).toEqual(["Salon"])
    const queryFn = vi.fn(async () => ["Salon", "Cuisine"])
    const off = new QueryObserver(after, {
      queryKey: ["rooms"],
      queryFn,
      staleTime: Infinity,
    }).subscribe(() => {})
    await vi.advanceTimersByTimeAsync(10)
    expect(queryFn).toHaveBeenCalledOnce()
    expect(after.getQueryData(["rooms"])).toEqual(["Salon", "Cuisine"])
    off()
  })

  it("leave out the accounts and the sessions", async () => {
    const { held, storage } = disk()
    const client = await open(storage)
    client.setQueryData(["users"], ["admin"])
    client.setQueryData(["sessions"], ["phone"])
    client.setQueryData(["rooms"], [])
    await wait()
    expect(held.value).toMatchObject({ answers: [{ key: ["rooms"] }] })
  })

  it("never show an installation the answer of another", async () => {
    const { storage } = disk()
    const before = await open(storage)
    before.setQueryData(["dashboard", 1, "overview"], "one")
    before.setQueryData(["weather", 1], "sun")
    await wait()
    const after = await open(storage)
    expect(after.getQueryData(["dashboard", 1, "overview"])).toBe("one")
    expect(after.getQueryData(["dashboard", 2, "overview"])).toBeUndefined()
    expect(after.getQueryData(["weather", 2])).toBeUndefined()
  })

  it("give the plan of the home to who asks for the last one only", async () => {
    const { storage } = disk()
    const before = await open(storage)
    before.setQueryData(["home-plan"], { revision: 3 })
    await wait()
    const after = await open(storage)
    expect(after.getQueryData(["home-plan"])).toBeUndefined()
    expect(keptAnswer(["home-plan"])).toEqual({ revision: 3 })
  })

  it("are left aside for another version, or after a week", async () => {
    const { storage } = disk()
    const before = await open(storage)
    before.setQueryData(["rooms"], ["Salon"])
    await wait()
    stops.splice(0).forEach((stop) => stop())
    expect((await open(storage, "2")).getQueryData(["rooms"])).toBeUndefined()
    vi.setSystemTime(Date.now() + 8 * DAY)
    expect((await open(storage)).getQueryData(["rooms"])).toBeUndefined()
  })

  it("forget what the server now refuses", async () => {
    const { held, storage } = disk()
    const client = await open(storage)
    client.setQueryData(["home-plan"], { revision: 3 })
    await client
      .fetchQuery({
        queryKey: ["home-plan"],
        queryFn: () => Promise.reject(new ApiError(403, "no")),
      })
      .catch(() => {})
    await wait()
    expect(held.value).toMatchObject({ answers: [] })
  })
})

describe("the end of a session", () => {
  it("leaves nothing, not even an answer on its way", async () => {
    const { held, storage } = disk()
    const client = await open(storage)
    client.setQueryData(["rooms"], ["Salon"])
    await wait()
    expect(held.value).toBeDefined()
    let answer: (names: string[]) => void = () => {}
    void client
      .fetchQuery({
        queryKey: ["devices"],
        queryFn: () => new Promise<string[]>((resolve) => (answer = resolve)),
      })
      .catch(() => {})
    await vi.advanceTimersByTimeAsync(1)

    clearTokens()
    signIn(2)
    answer(["Lampe"])
    await wait()
    expect(client.getQueryData(["rooms"])).toBeUndefined()
    expect(held.value).toBeUndefined()
  })

  it("leaves what the whole application waits for", async () => {
    const client = await open(disk().storage)
    client.setQueryData(["setup"], { needs_setup: false })
    clearTokens()
    expect(client.getQueryData(["setup"])).toEqual({ needs_setup: false })
  })

  it("in another tab stops this one from writing", async () => {
    const { held, storage } = disk()
    const client = await open(storage)
    client.setQueryData(["rooms"], ["Salon"])
    // The other tab only changes the storage they share.
    localStorage.removeItem("breezone.refresh_token")
    await wait()
    expect(held.value).toBeUndefined()
    expect(client.getQueryData(["rooms"])).toBeUndefined()
  })

  it("shows nothing of a user to the next", async () => {
    const { storage } = disk()
    const client = await open(storage)
    client.setQueryData(["rooms"], ["Salon"])
    await wait()
    signIn(2)
    expect(client.getQueryData(["rooms"])).toBeUndefined()
    expect((await open(storage)).getQueryData(["rooms"])).toBeUndefined()
  })
})

it("a storage that does not answer does not hold the page", async () => {
  const opening = open({
    ...disk().storage,
    read: () => new Promise(() => {}),
  })
  await vi.advanceTimersByTimeAsync(600)
  expect(await opening).toBeInstanceOf(QueryClient)
})
