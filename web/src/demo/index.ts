// The demonstration (`npm run build:demo`, https://breezone.cloud/demo/): the web UI as it is, over
// a server simulated in the page. Never part of the build the server ships.
import { currentUser, storeTokens } from "@/lib/api"
import { basePath } from "@/lib/base"
import { answer, REFRESH, snapshot, USER } from "@/demo/server"
import { w } from "@/demo/words"

const LIVE_MS = 5_000

/** The live channel: says hello, then the state of the zones. */
class LiveChannel {
  onopen: (() => void) | null = null
  onmessage: ((e: { data: string }) => void) | null = null
  onclose: (() => void) | null = null
  onerror: (() => void) | null = null
  readyState: number = WebSocket.CONNECTING
  private timer?: ReturnType<typeof setInterval>

  constructor() {
    setTimeout(() => {
      if (this.readyState !== WebSocket.CONNECTING) return
      this.readyState = WebSocket.OPEN
      this.onopen?.()
      this.say({ type: "hello" })
      this.say(snapshot())
      this.timer = setInterval(() => this.say(snapshot()), LIVE_MS)
    })
  }

  private say(message: unknown) {
    this.onmessage?.({ data: JSON.stringify(message) })
  }

  send() {}

  close() {
    if (this.readyState === WebSocket.CLOSED) return
    clearInterval(this.timer)
    this.readyState = WebSocket.CLOSED
    this.onclose?.()
  }
}

const parsed = (body: unknown) => {
  try {
    return typeof body === "string" ? JSON.parse(body) : {}
  } catch {
    return {}
  }
}

/** Says that this is the demonstration, in the empty part of the header, and leads to the installation. */
function badge() {
  const link = document.createElement("a")
  link.href = "https://breezone.cloud/#start"
  link.className =
    "fixed top-4 left-1/2 z-40 flex h-8 -translate-x-1/2 items-center gap-2 rounded-full border bg-card px-3 text-xs whitespace-nowrap"
  const short = document.createElement("span")
  short.textContent = w("Démo", "Demo", "Demo")
  const long = document.createElement("span")
  long.className = "hidden text-primary md:inline"
  long.textContent = w(
    "Installer Breezone",
    "Install Breezone",
    "Instalar Breezone"
  )
  link.append(short, long)
  document.body.append(link)
}

/** The site is static files: its 404 page sends a deep link here as `/demo/?go=/energie`. */
function openAsked() {
  const go = new URLSearchParams(location.search).get("go")
  if (go?.startsWith("/") && !go.startsWith("//"))
    history.replaceState(null, "", `${basePath}${go}`)
}

export function startDemo() {
  openAsked()
  badge()
  const network = window.fetch.bind(window)
  window.fetch = async (input, init) => {
    const url = new URL(
      input instanceof Request ? input.url : input,
      location.href
    )
    const path = url.pathname.slice(basePath.length)
    if (url.origin !== location.origin || !path.startsWith("/api/"))
      return network(input, init)
    const { status, body, type } = await answer({
      method: init?.method ?? "GET",
      path,
      query: url.searchParams,
      body: () => parsed(init?.body),
    })
    return new Response(
      body === undefined
        ? null
        : type
          ? (body as string)
          : JSON.stringify(body),
      { status, headers: { "Content-Type": type ?? "application/json" } }
    )
  }
  window.WebSocket = new Proxy(WebSocket, {
    construct: (Socket, args: [string, string?]) =>
      new URL(args[0]).pathname === `${basePath}/api/ws`
        ? new LiveChannel()
        : new Socket(...args),
  })
  // Signed in from the start.
  if (currentUser()?.username !== USER.username)
    storeTokens({
      access_token: "",
      refresh_token: REFRESH,
      token_type: "Bearer",
      expires_in: 0,
      refresh_expires_at: 0,
      user: USER,
    })
}
