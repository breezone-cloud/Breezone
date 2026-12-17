/**
 * Actions sent again when the network loses them. Each action carries an `Idempotency-Key`: the
 * server runs it once and answers a copy with the first answer, even when the action failed. So
 * a copy never runs an action twice ("next track" stays one step); a setting a device missed is
 * asked again by the server itself.
 */

/** The header carrying the key of an action. */
export const IDEMPOTENCY_HEADER = "Idempotency-Key"

/** The biggest JSON body sent again (64 KiB): bigger, a lost answer is not tried again. */
export const MAX_RETRIED_BODY = 64 * 1024

/** Waits before each new try. */
export const RETRY_DELAYS_MS = [300, 1000]

/** What the server answers when it could not do the action now: tried again. */
const TRY_AGAIN = new Set([502, 503, 504])

const MUTATIONS = new Set(["POST", "PUT", "PATCH", "DELETE"])

/** Whether a request changes something, and so carries a key. */
export function isMutation(method: string): boolean {
  return MUTATIONS.has(method.toUpperCase())
}

/** A new key. `crypto.randomUUID` needs HTTPS; a Breezone on the LAN is often plain HTTP. */
export function newActionKey(): string {
  const bytes = new Uint8Array(16)
  crypto.getRandomValues(bytes)
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("")
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms))

/**
 * Sends, and sends again after a lost answer (no answer at all, or 502/503/504), at most
 * `delays.length` more times. A refusal (4xx) is final.
 */
export async function withRetry(
  send: () => Promise<Response>,
  delays: number[] = RETRY_DELAYS_MS,
  wait: (ms: number) => Promise<unknown> = sleep
): Promise<Response> {
  for (let attempt = 0; ; attempt++) {
    const last = attempt >= delays.length
    try {
      const res = await send()
      if (last || !TRY_AGAIN.has(res.status)) return res
    } catch (e) {
      // `fetch` rejects (TypeError) only when no answer came; an abort is the caller's.
      if (last || (e instanceof DOMException && e.name === "AbortError"))
        throw e
    }
    await wait(delays[attempt])
  }
}
