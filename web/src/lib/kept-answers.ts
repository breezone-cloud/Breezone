import type { QueryClient, QueryKey } from "@tanstack/react-query"
import { currentUser, isSignedIn, onAuthChange } from "@/lib/api"
import { basePath } from "@/lib/base"
import { lang } from "@/lib/i18n"
import { forgetQueries } from "@/lib/query-client"

// The last answers of the server, kept in this browser from one visit to the next: the home shows
// at once, then as the server tells it. The mobile app does the same (`Answers.kt`).

/** What is kept, by the start of the key: nothing of the accounts, the sessions or the settings. */
const KEPT = new Set([
  "charted",
  "dashboard",
  "devices",
  "home-plan",
  "me",
  "menu",
  "rooms",
  "routines",
  "scenes",
  "status",
  "traits",
  "ui-pages",
  "weather",
])
/** Only given by [keptAnswer]: its editor starts from the first answer it gets, so never an old one. */
const ASKED_FOR = new Set(["home-plan"])

const MAX_AGE_MS = 7 * 24 * 3_600_000
const FIRST_WRITE_MS = 3_000
const WRITE_EVERY_MS = 60_000
/** A storage slower than this is not worth the wait. */
const READ_WITHIN_MS = 500

type Answer = { key: QueryKey; data: unknown; at: number }
type Record = {
  user: number
  /** The version of the interface: the answers may have another shape for the next one. */
  build: string
  lang: string
  answers: Answer[]
}

export type Storage = {
  read: () => Promise<unknown>
  write: (value: unknown) => Promise<unknown>
  erase: () => Promise<unknown>
}

const STORE = "answers"

/** IndexedDB, also there without HTTPS (unlike the Cache API); one record by path of the app. */
export function browserStorage(): Storage {
  let opened: Promise<IDBDatabase> | undefined
  const open = () =>
    (opened ??= new Promise((resolve, reject) => {
      const asked = indexedDB.open("breezone", 1)
      asked.onupgradeneeded = () => asked.result.createObjectStore(STORE)
      asked.onsuccess = () => resolve(asked.result)
      asked.onerror = () => reject(asked.error)
    }))
  const run = async (
    mode: IDBTransactionMode,
    ask: (store: IDBObjectStore) => IDBRequest
  ) => {
    const db = await open()
    return new Promise<unknown>((resolve, reject) => {
      const transaction = db.transaction(STORE, mode)
      const asked = ask(transaction.objectStore(STORE))
      transaction.oncomplete = () => resolve(asked.result)
      transaction.onabort = () => reject(transaction.error)
    })
  }
  const at = basePath || "/"
  return {
    read: () => run("readonly", (s) => s.get(at)),
    write: (value) => run("readwrite", (s) => s.put(value, at)),
    erase: () => run("readwrite", (s) => s.delete(at)),
  }
}

const signedInUser = () => (isSignedIn() ? (currentUser()?.id ?? null) : null)

/** The name of the entry file changes with anything of the interface. */
const thisBuild = () =>
  document.querySelector('script[type="module"][src]')?.getAttribute("src") ??
  ""

const kept = new Map<string, Answer>()

/** The last answer known, maybe of an earlier visit, to show while the server is asked. */
export const keptAnswer = <T>(key: QueryKey) =>
  kept.get(JSON.stringify(key))?.data as T | undefined

/**
 * Puts back the answers of the last visit, to be asked again as soon as they are shown, then keeps
 * the new ones. Signing out, a session withdrawn or another user leaves nothing, here or in memory.
 */
export async function keepAnswers(
  client: QueryClient,
  storage: Storage,
  build = thisBuild()
): Promise<() => void> {
  let owner = signedInUser()
  let timer: ReturnType<typeof setTimeout> | undefined
  let writtenAt = 0
  // One after the other: a write never lands after the erasure that follows it.
  let queue: Promise<unknown> = Promise.resolve()
  const then = (next: () => Promise<unknown> | undefined) => {
    queue = queue.then(next).catch(() => {})
    return queue
  }

  const checkOwner = () => {
    const user = signedInUser()
    if (user === owner) return
    const before = owner
    owner = user
    kept.clear()
    clearTimeout(timer)
    timer = undefined
    if (before === null) return
    forgetQueries(client)
    void then(storage.erase)
  }

  const write = () => {
    clearTimeout(timer)
    timer = undefined
    writtenAt = Date.now()
    void then(() => {
      // Another tab may have signed out, which this one is not told.
      checkOwner()
      if (owner === null) return
      const record: Record = {
        user: owner,
        build,
        lang: lang(),
        answers: [...kept.values()],
      }
      return storage.write(record)
    })
  }

  const restore = (record: Record | undefined) => {
    if (owner === null || record?.user !== owner) return
    if (record.build !== build || record.lang !== lang()) return
    for (const answer of record.answers) {
      const { key, data, at } = answer
      const name = String(key[0])
      if (!KEPT.has(name) || Date.now() - at > MAX_AGE_MS) continue
      kept.set(JSON.stringify(key), answer)
      if (ASKED_FOR.has(name)) continue
      client.setQueryData(key, data, { updatedAt: at })
      // Asked again however long the pages trust an answer.
      void client.invalidateQueries({
        queryKey: key,
        exact: true,
        refetchType: "none",
      })
    }
  }

  kept.clear()
  if (owner !== null) {
    let late: ReturnType<typeof setTimeout> | undefined
    const record = await Promise.race([
      storage.read().catch(() => undefined),
      new Promise<undefined>((resolve) => {
        late = setTimeout(resolve, READ_WITHIN_MS, undefined)
      }),
    ])
    clearTimeout(late)
    checkOwner()
    restore(record as Record | undefined)
  }

  const cache = client.getQueryCache()
  const offCache = cache.subscribe((event) => {
    if (event.type !== "updated" || owner === null) return
    const { query, action } = event
    if (!KEPT.has(String(query.queryKey[0]))) return
    // An answer that comes once its query was cleared is of the user before.
    if (cache.get(query.queryHash) !== query) return
    const key = JSON.stringify(query.queryKey)
    if (action.type === "success") {
      kept.set(key, {
        key: query.queryKey,
        data: query.state.data,
        at: query.state.dataUpdatedAt,
      })
    } else if (action.type === "error" && isRefusal(action.error)) {
      kept.delete(key)
    } else return
    timer ??= setTimeout(
      write,
      Math.max(FIRST_WRITE_MS, writtenAt + WRITE_EVERY_MS - Date.now())
    )
  })
  const offAuth = onAuthChange(checkOwner)
  const leaving = () => {
    if (document.visibilityState === "hidden" && timer !== undefined) write()
  }
  document.addEventListener("visibilitychange", leaving)
  return () => {
    offCache()
    offAuth()
    document.removeEventListener("visibilitychange", leaving)
    clearTimeout(timer)
  }
}

/** Gone, or no longer for this user. */
const isRefusal = (e: unknown) =>
  e instanceof Error &&
  "status" in e &&
  [401, 403, 404].includes(e.status as number)
