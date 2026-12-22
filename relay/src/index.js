// The relay of the notifications: Google and Apple take the notifications of an app from its
// publisher only, so the Breezone servers give theirs to this Worker, which passes them on to
// Firebase Cloud Messaging (and, through it, to Apple). A message is encrypted with a key that only
// the server and the phone have: nothing here can read it, and nothing is stored nor logged.
//
//   POST /v1/send {token, platform: "android"|"ios", ref, data}
//     204 passed on · 400 not a message · 410 the app is no longer on this phone
//     429 too many · 502 Firebase refuses or does not answer

const SCOPE = "https://www.googleapis.com/auth/firebase.messaging"
const TOKEN_URL = "https://oauth2.googleapis.com/token"
/** A message undelivered for a day (a phone off) is dropped. */
const KEPT_S = 86400
/** A notification holds 4 KB in all. */
const MAX_BODY = 8192
const MAX_DATA = 3000

/** The access to Firebase, kept by this instance until it is about to end. */
let access = null

const base64url = (bytes) =>
  btoa(String.fromCharCode(...new Uint8Array(bytes)))
    .replaceAll("+", "-")
    .replaceAll("/", "_")
    .replaceAll("=", "")

const text = (value) => new TextEncoder().encode(value)

async function accessToken(account) {
  const now = Math.floor(Date.now() / 1000)
  if (access && access.account === account.client_email && access.until > now + 60) return access.token
  const pem = account.private_key.replace(/-----[^-]+-----|\s/g, "")
  const key = await crypto.subtle.importKey(
    "pkcs8",
    Uint8Array.from(atob(pem), (c) => c.charCodeAt(0)),
    { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" },
    false,
    ["sign"]
  )
  const claims = { iss: account.client_email, scope: SCOPE, aud: TOKEN_URL, iat: now, exp: now + 3600 }
  const unsigned = [{ alg: "RS256", typ: "JWT" }, claims].map((part) => base64url(text(JSON.stringify(part)))).join(".")
  const signature = await crypto.subtle.sign("RSASSA-PKCS1-v1_5", key, text(unsigned))
  const answer = await fetch(TOKEN_URL, {
    method: "POST",
    body: new URLSearchParams({
      grant_type: "urn:ietf:params:oauth:grant-type:jwt-bearer",
      assertion: `${unsigned}.${base64url(signature)}`,
    }),
  })
  if (!answer.ok) throw new Error(`no access to Firebase: HTTP ${answer.status}`)
  const given = await answer.json()
  access = { account: account.client_email, token: given.access_token, until: now + given.expires_in }
  return access.token
}

/** What was asked, when it is a message; `null` otherwise. */
export function read(body) {
  const { token, platform, ref, data } = body ?? {}
  const strings = [token, platform, ref, data].every((v) => typeof v === "string")
  if (!strings || !["android", "ios"].includes(platform)) return null
  if (!/^[\x21-\x7e]{32,1024}$/.test(token) || !/^[0-9a-f]{8,64}$/.test(ref)) return null
  if (data.length > MAX_DATA || !/^[A-Za-z0-9+/]+={0,2}$/.test(data)) return null
  return { token, platform, ref, data }
}

/** The message as Firebase takes it. */
export function message({ token, platform, ref, data }, now) {
  // Android: the app itself is woken up, decrypts and shows.
  if (platform === "android") return { token, data: { ref, data }, android: { priority: "HIGH", ttl: `${KEPT_S}s` } }
  // iOS shows by itself: the extension of the app replaces this text by the decrypted one.
  return {
    token,
    apns: {
      headers: { "apns-push-type": "alert", "apns-priority": "10", "apns-expiration": String(now + KEPT_S) },
      payload: { aps: { alert: { title: "Breezone", "loc-key": "PUSH_PLACEHOLDER" }, sound: "default", "mutable-content": 1 }, ref, data },
    },
  }
}

const answer = (status) => new Response(null, { status })

async function allowed(limiter, key) {
  return !limiter || (await limiter.limit({ key })).success
}

export default {
  async fetch(request, env) {
    const { pathname } = new URL(request.url)
    if (pathname !== "/v1/send") return answer(404)
    if (request.method !== "POST") return answer(405)
    if (!(await allowed(env.PER_SERVER, request.headers.get("cf-connecting-ip") ?? "unknown"))) return answer(429)
    const raw = await request.text()
    let asked = null
    try {
      asked = raw.length <= MAX_BODY ? read(JSON.parse(raw)) : null
    } catch {
      // Not JSON.
    }
    if (!asked) return answer(400)
    if (!(await allowed(env.PER_PHONE, asked.token))) return answer(429)

    try {
      const account = JSON.parse(env.FIREBASE_SERVICE_ACCOUNT)
      const sent = await fetch(`https://fcm.googleapis.com/v1/projects/${account.project_id}/messages:send`, {
        method: "POST",
        headers: { authorization: `Bearer ${await accessToken(account)}`, "content-type": "application/json" },
        body: JSON.stringify({ message: message(asked, Math.floor(Date.now() / 1000)) }),
      })
      if (sent.ok) return answer(204)
      if (sent.status === 401) access = null
      const refused = await sent.json().catch(() => null)
      const code = refused?.error?.details?.find((d) => d.errorCode)?.errorCode
      if (code === "UNREGISTERED" || code === "SENDER_ID_MISMATCH") return answer(410)
      return answer(sent.status === 429 ? 429 : 502)
    } catch {
      return answer(502)
    }
  },
}
