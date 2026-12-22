import assert from "node:assert/strict"
import { generateKeyPairSync, verify } from "node:crypto"
import { afterEach, test } from "node:test"

import relay, { message, read } from "../src/index.js"

const { privateKey, publicKey } = generateKeyPairSync("rsa", { modulusLength: 2048 })
const account = (name) =>
  JSON.stringify({
    project_id: "a-project",
    client_email: `${name}@example.org`,
    private_key: privateKey.export({ type: "pkcs8", format: "pem" }),
  })

const asked = { token: "t".repeat(40), platform: "android", ref: "0011223344556677", data: "AAECAwQF" }
const post = (body) =>
  new Request("https://relay.test/v1/send", { method: "POST", body: typeof body === "string" ? body : JSON.stringify(body) })

const realFetch = globalThis.fetch
afterEach(() => {
  globalThis.fetch = realFetch
})

/** Google, answering `status` and `code` to a message. */
function google(status = 200, code = undefined) {
  const calls = []
  globalThis.fetch = async (url, init) => {
    calls.push({ url: String(url), init })
    if (String(url).includes("oauth2")) return Response.json({ access_token: "an-access", expires_in: 3600 })
    return Response.json(code ? { error: { details: [{ errorCode: code }] } } : {}, { status })
  }
  return calls
}

test("a message is passed on, with one access for several", async () => {
  const calls = google()
  const env = { FIREBASE_SERVICE_ACCOUNT: account("one") }
  assert.equal((await relay.fetch(post(asked), env)).status, 204)
  assert.equal((await relay.fetch(post(asked), env)).status, 204)
  assert.deepEqual(
    calls.map((c) => new URL(c.url).host),
    ["oauth2.googleapis.com", "fcm.googleapis.com", "fcm.googleapis.com"]
  )
  const [head, claims, signature] = calls[0].init.body.get("assertion").split(".")
  assert.ok(verify("RSA-SHA256", Buffer.from(`${head}.${claims}`), publicKey, Buffer.from(signature, "base64url")))
  assert.equal(JSON.parse(Buffer.from(claims, "base64url")).iss, "one@example.org")
  assert.equal(calls[1].init.headers.authorization, "Bearer an-access")
  assert.deepEqual(JSON.parse(calls[1].init.body).message.data, { ref: asked.ref, data: asked.data })
})

test("an iPhone shows a text to replace", () => {
  const { apns } = message({ ...asked, platform: "ios" }, 1000)
  assert.equal(apns.payload.aps["mutable-content"], 1)
  assert.equal(apns.payload.data, asked.data)
  assert.equal(apns.headers["apns-expiration"], "87400")
})

test("what Firebase answers is told to the server", async () => {
  const env = { FIREBASE_SERVICE_ACCOUNT: account("two") }
  for (const [status, code, expected] of [
    [404, "UNREGISTERED", 410],
    [403, "SENDER_ID_MISMATCH", 410],
    [429, "QUOTA_EXCEEDED", 429],
    [500, "INTERNAL", 502],
    [401, "THIRD_PARTY_AUTH_ERROR", 502],
  ]) {
    google(status, code)
    assert.equal((await relay.fetch(post(asked), env)).status, expected, code)
  }
  globalThis.fetch = async () => {
    throw new Error("network")
  }
  assert.equal((await relay.fetch(post(asked), { FIREBASE_SERVICE_ACCOUNT: account("three") })).status, 502)
  assert.equal((await relay.fetch(post(asked), {})).status, 502, "no key set")
})

test("anything else is refused before Google", async () => {
  const calls = google()
  const env = { FIREBASE_SERVICE_ACCOUNT: account("four") }
  const wrong = [
    "not json",
    "null",
    { ...asked, token: "short" },
    { ...asked, platform: "web" },
    { ...asked, ref: "../x" },
    { ...asked, data: "a message in clear" },
    { ...asked, data: "A".repeat(3001) },
    { ...asked, data: undefined },
    { ...asked, extra: "x".repeat(9000) },
  ]
  for (const body of wrong) assert.equal((await relay.fetch(post(body), env)).status, 400)
  assert.equal((await relay.fetch(new Request("https://relay.test/v1/send"), env)).status, 405)
  assert.equal((await relay.fetch(new Request("https://relay.test/"), env)).status, 404)
  const busy = { limit: async () => ({ success: false }) }
  assert.equal((await relay.fetch(post(asked), { ...env, PER_PHONE: busy })).status, 429)
  assert.equal((await relay.fetch(post(asked), { ...env, PER_SERVER: busy })).status, 429)
  assert.equal(calls.length, 0)
  assert.deepEqual(read({ ...asked, extra: 1 }), asked)
})
