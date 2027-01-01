// The demonstration's server: it answers the API of Breezone (docs/API.md) from the page itself.
// Nothing leaves the browser, and what the visitor changes is forgotten on the next load.
import type {
  Automation,
  AutomationInput,
  CatalogPage,
  ComfortProfileInput,
  ChargeProfileInput,
  DashboardLayout,
  DeviceInput,
  MenuBoard,
  MenuItem,
  RoutineInput,
  SourceView,
  Timer,
  TokenPair,
  ZoneCommand,
  Action,
} from "@/lib/api"
import type { HomePlan, HomePlanView } from "@/lib/home-plan"
import type { WeatherHour, WeatherView } from "@/lib/weather"
import * as catalog from "@/demo/catalog"
import * as energy from "@/demo/energy"
import * as house from "@/demo/home"
import * as rules from "@/demo/rules"
import { plan } from "@/demo/plan"
import { cameraPicture, cover } from "@/demo/pictures"
import { w } from "@/demo/words"

export type Answer = { status: number; body?: unknown; type?: string }
export type Asked = {
  method: string
  /** Under the path of the app: `/api/devices`. */
  path: string
  query: URLSearchParams
  body: () => unknown
}

export const USER = { id: 1, username: "demo", role: "admin" } as const
export const REFRESH = "demo"

const { now, midnight } = energy
const NONE: Answer = { status: 204 }
const ok = (body: unknown): Answer => ({ status: 200, body })
const missing = (): Answer => ({ status: 404, body: { error: "not found" } })
const unavailable = (): Answer => ({
  status: 403,
  body: {
    error: w(
      "Indisponible en démonstration",
      "Not available in the demonstration",
      "No disponible en la demostración"
    ),
  },
})

const tokens = (): TokenPair => ({
  access_token: "demo",
  refresh_token: REFRESH,
  token_type: "Bearer",
  expires_in: 86_400,
  refresh_expires_at: now() + 365 * 86_400,
  user: USER,
})

const rights = { zones: true, routines: true, schedules: true }
const me = {
  ...USER,
  session_id: 1,
  access: null,
  rights,
  language: null as string | null,
  web_theme: null as string | null,
  news_seen: null,
  first_steps_hidden: true,
}

const user = (id: number, username: string, role: string, home: boolean) => ({
  id,
  username,
  role,
  created_at: midnight(now(), -200),
  grants:
    role === "admin"
      ? []
      : [{ home: 0, scope: "all", ref: "", permission: "control" }],
  routines: [],
  access: [],
  notifications: true,
  phones: [],
  home,
})
const users = [
  user(1, USER.username, USER.role, true),
  user(2, "Camille", "user", false),
]

const created = midnight(now(), -200)
const sources = (): SourceView[] =>
  house.SOURCES.map(([driver, name, model]) => ({
    id: house.sourceId(driver),
    driver,
    name,
    config: {},
    enabled: true,
    created_at: created,
    status: {
      state: "online",
      last_seen: now(),
      last_error: null,
      model,
      firmware: null,
    },
    devices: house.devices.filter((d) => d.source === driver).length,
  }))

function weather(): WeatherView {
  const temp = (ts: number) =>
    energy.r1(
      10.5 + 5.5 * Math.sin(((energy.hourOf(ts) - 9) / 24) * 2 * Math.PI)
    )
  const t = now()
  const hours = Array.from({ length: 24 }, (_, i): WeatherHour => {
    const ts = t - (t % 3600) + i * 3600
    return {
      ts,
      temperature: temp(ts),
      code: i > 9 && i < 13 ? 61 : i > 5 ? 3 : 1,
      precipitation_probability: i > 9 && i < 13 ? 60 : 5,
    }
  })
  return {
    weather: {
      place: "Annecy, Haute-Savoie",
      temperature: temp(t),
      apparent: energy.r1(temp(t) - 1.5),
      code: 2,
      precipitation: 0,
      wind: 11,
      today_min: 5,
      today_max: 16,
      tomorrow_min: 6,
      tomorrow_max: 14,
      tomorrow_code: 61,
      hours,
      read_at: t - 300,
    },
    sun: rules.sun(),
    online: true,
  }
}

const dashboards = new Map<string, DashboardLayout>()
let menu: MenuItem[] = [{ id: "home_3d", hidden: false }]
let homePlan: HomePlanView = {
  plan,
  unreadable: false,
  revision: 1,
  can_edit: true,
}
let scene: HomePlanView["scene"]
let settings = { paused_until: null as number | null, ntfy_url: "" }

/** The words of an automation made here: the names of its devices, no more. */
function saved(input: AutomationInput, old?: Automation): Automation {
  const a: Automation = {
    ...(old ?? rules.automations[0]),
    ...input,
    id: old?.id ?? rules.newId(),
    status: {
      value: null,
      unit: null,
      holds: null,
      conditions: input.conditions.map(() => null),
      next_at: null,
      running: false,
    },
    last_run_at: old?.last_run_at ?? null,
    updated_at: now(),
  }
  const done = input.actions.map((s) =>
    "device_id" in s ? house.named(s.device_id!).name : input.name
  )
  if (!old || JSON.stringify(old.triggers) !== JSON.stringify(input.triggers))
    a.summary = {
      when: input.name,
      triggers: [input.name],
      conditions: [],
      joined: "",
      actions: done,
      else: [],
      over: [],
    }
  return a
}

const albums = [
  [
    w("Quatre saisons", "Four seasons", "Cuatro estaciones"),
    "Les Hautes Terres",
    205,
  ],
  [w("Rives", "Shores", "Orillas"), "Ada Morel", 28],
  [w("Lumière d'août", "August light", "Luz de agosto"), "Trio Belvédère", 330],
  [w("Nuit claire", "Clear night", "Noche clara"), "Milo Sarre", 265],
] as const
const songs = (path: string): CatalogPage => {
  const album = albums[Number(path) || 0]
  return {
    title: album[0],
    items: Array.from({ length: 6 }, (_, i) => ({
      kind: "track",
      title: `${album[0]} ${i + 1}`,
      artist: album[1],
      art: cover(album[2]),
      duration: 180 + i * 17,
    })),
  }
}
const shelf = (): CatalogPage => ({
  title: w("Albums", "Albums", "Álbumes"),
  items: albums.map(([title, artist, hue], i) => ({
    kind: "album",
    title,
    artist,
    path: String(i),
    art: cover(hue),
  })),
})

const version = "demo"

/** The reads that need nothing but the answer. */
const READS: Record<string, () => unknown> = {
  "/api/setup": () => ({ needs_setup: false }),
  "/api/version": () => ({
    name: "Breezone",
    version,
    api_version: 1,
    min_client_api: 1,
  }),
  "/api/me": () => me,
  "/api/status": () => [house.home],
  "/api/installations": () => [
    {
      id: house.HOME,
      name: house.home.name,
      host: house.home.host,
      port: house.home.port,
      enabled: true,
      created_at: created,
      location: house.home.location,
      country: "FR",
      location_set: true,
      mac: null,
      cloud_id: null,
      node_id: null,
      remote_id: null,
      record_demand: true,
    },
  ],
  "/api/devices": () => house.devices,
  "/api/devices/charted": () =>
    house.devices.flatMap((d) => {
      const fields = Object.keys(house.measuresOf(d))
      return fields.length ? [{ device_id: d.id, fields }] : []
    }),
  "/api/rooms": () => house.rooms,
  "/api/traits": () => catalog.traits,
  "/api/drivers": catalog.drivers,
  "/api/modules": catalog.modules,
  "/api/modules/library": catalog.library,
  "/api/modules/repositories": () => [
    {
      id: 1,
      name: "Breezone",
      url: null,
      official: true,
      enabled: true,
      modules: [],
    },
  ],
  "/api/modules/next": () => [],
  "/api/ui/pages": catalog.pages,
  "/api/sources": sources,
  "/api/accounts": () => [],
  "/api/scenes": () =>
    [
      ["relax", w("Détente", "Relax", "Relax"), 1, [101, 105]],
      ["reading", w("Lecture", "Reading", "Lectura"), 1, [101]],
      ["dinner", w("Dîner", "Dinner", "Cena"), 4, [102]],
    ].map(([id, name, room, device_ids]) => ({
      source_id: house.sourceId("hue"),
      id,
      name,
      room: house.roomName(room as number),
      device_ids,
    })),
  "/api/routines": () => rules.routines,
  "/api/automations": rules.automationsNow,
  "/api/automations/settings": () => settings,
  "/api/automations/conditions": () => [],
  "/api/automations/unreadable": () => [],
  "/api/timers": () => rules.timers,
  "/api/presence": () => rules.presence,
  "/api/comfort/profiles": rules.profilesNow,
  "/api/comfort/plan": rules.comfortPlan,
  "/api/charging/profiles": rules.chargeProfilesNow,
  "/api/charging/automations": rules.chargeAutomations,
  "/api/surplus": rules.surplus,
  "/api/shedding": rules.shedding,
  "/api/energy/live": () => energy.live(house.named),
  "/api/energy/linky": () => ({ prm: null, days: [], role: "none" }),
  "/api/energy/range": () => ({
    first_day: energy.dayName(midnight(now(), -energy.DAYS)),
  }),
  "/api/electricity/offers": () => [],
  "/api/weather": weather,
  "/api/home/plan": () => ({ ...homePlan, scene }),
  "/api/home/plan/proposal": () => ({ proposal: null }),
  "/api/users": () => users,
  "/api/sessions": () => [
    {
      id: 1,
      device_name: w("Ce navigateur", "This browser", "Este navegador"),
      created_at: now(),
      last_used_at: now(),
      expires_at: now() + 365 * 86_400,
      current: true,
    },
  ],
  "/api/tokens": () => [],
  "/api/shares": () => [],
  "/api/nodes": () => [],
  "/api/node": () => ({ node_id: "demo", name: "Breezone", public_url: null }),
  "/api/system/incidents": () => [],
  "/api/system/update": () => ({
    current: version,
    latest: null,
    notes: null,
    published_at: null,
    url: null,
    available: false,
    can_install: false,
    reason: "disabled",
    state: "idle",
    progress: null,
    error: null,
    checked_at: null,
    rolled_back: null,
    beta: false,
    prerelease: false,
    auto: false,
  }),
  "/api/system/history": () => ({
    history_days: 90,
    events_days: 30,
    defaults: { history_days: 90, events_days: 30 },
    hourly_days: 1825,
    size: { file_bytes: 48_000_000, free_bytes: 0, wal_bytes: 0 },
  }),
  "/api/news": () => ({ version, releases: [] }),
  "/api/events": () => rules.events,
  "/api/thread": () => ({ available: false, routes: [] }),
  "/api/thread/networks": () => [],
  "/api/zigbee/setup": () => ({
    available: false,
    configured: false,
    host: "",
    token: null,
    coordinator: null,
    moving: false,
    starting: false,
    networks: [],
    more: false,
    coordinators: [],
  }),
  "/api/zwave/setup": () => ({
    available: false,
    configured: false,
    requested: false,
  }),
  "/api/mqtt/broker": () => ({
    available: false,
    on: false,
    running: false,
    port: 1883,
    user: "breezone",
    password: null,
    local_host: "",
  }),
  "/api/media/settings": () => ({
    lan_url: "http://192.0.2.10:8427",
    guessed: false,
    in_container: false,
  }),
  "/api/media/folder": () => ({
    configured: false,
    path: "",
    folders: [],
    tracks: [],
    truncated: false,
  }),
  "/api/discovery/settings": () => ({
    subnet: null,
    effective: null,
    in_container: false,
  }),
  "/api/discovery/matter": () => ({ host: null }),
  "/api/import/last": () => null,
  "/api/cloud": () => ({
    auto_sync: false,
    email: null,
    last_sync: null,
    last_error: null,
    installations: [],
    default_subnet: null,
  }),
  "/api/airzone/routines": () => [],
  "/api/airzone/schedules/copy": () => ({
    last_sync: null,
    last_error: null,
    account: false,
    schedules: [],
  }),
}

export async function answer(asked: Asked): Promise<Answer> {
  house.refresh()
  const read = asked.method === "GET" ? READS[asked.path] : undefined
  if (read) return ok(await read())
  const [, root, ...rest] = asked.path.split("/")
  if (root !== "api") return missing()
  const [part, ...more] = rest
  return (
    PARTS[part]?.(more, asked) ??
    (asked.method === "GET" ? missing() : unavailable())
  )
}

type Part = (p: string[], asked: Asked) => Answer | undefined

/** What is under each part of the API: `/api/devices/…`; nothing said: not in the demonstration. */
const PARTS: Record<string, Part> = {
  auth: ([what]) => (what === "logout" ? NONE : ok(tokens())),

  me([what], { method, body }) {
    if (method !== "PUT" || what === "password") return
    const input = body() as Record<string, never>
    if (what === "language") me.language = input.language
    if (what === "web-theme") me.web_theme = input.theme
    if (what === "first-steps") me.first_steps_hidden = input.hidden
    return NONE
  },

  installations: ([id, what, ...p], asked) =>
    Number(id) === house.HOME ? installation(what, p, asked) : undefined,

  control(_, { body }) {
    const { actions } = body() as { actions: Action[] }
    return ok({ results: rules.runActions(actions) })
  },

  devices([id, what, then], { method, query, body }) {
    const d = house.find(Number(id))
    if (!d) return missing()
    if (!what && method === "PUT")
      return ok(house.update(d, body() as DeviceInput))
    switch (what) {
      case "actions": {
        const a = body() as {
          trait: string
          action: string
          params: Record<string, unknown>
        }
        return ok(house.act(d, a.trait, a.action, a.params))
      }
      case "history": {
        const until = Number(query.get("until")) || now()
        const from =
          Number(query.get("from")) ||
          until - (Number(query.get("hours")) || 24) * 3600
        const bucket =
          Number(query.get("bucket")) ||
          (until - from) / (Number(query.get("points")) || 96)
        return ok(house.history(d, from, until, Math.round(bucket)))
      }
      case "forecast":
        return ok(house.forecast())
      case "comfort":
        return ok(rules.deviceComfort())
      case "charging":
        if (then === "now" && method === "POST")
          rules.startCharge(body() as object)
        else if (then === "now") rules.stopCharge()
        else if (then === "current")
          rules.setTakesCurrent((body() as { on: boolean }).on)
        house.refresh()
        return ok(rules.charging())
      case "picture":
        return {
          status: 200,
          type: "image/svg+xml",
          body: cameraPicture(d.kind === "doorbell" ? "door" : "garden"),
        }
      case "browse":
        return ok(query.get("path") ? songs(query.get("path")!) : shelf())
    }
  },

  rooms([id, what], { method, body }) {
    if (what) return
    if (method === "DELETE") {
      house.removeRoom(Number(id))
      return NONE
    }
    const input = body() as { name: string; position: number; icon?: string }
    return ok(house.saveRoom(id ? Number(id) : null, input))
  },

  scenes([, id]) {
    const looks: Record<string, [number, object][]> = {
      relax: [
        [101, { on: true, brightness: 45, color: "#ff9a5c" }],
        [105, { on: true, brightness: 30, color: "#b25dff" }],
      ],
      reading: [[101, { on: true, brightness: 90, color_temp: 4000 }]],
      dinner: [[102, { on: true, brightness: 60, color_temp: 2400 }]],
    }
    for (const [device, look] of looks[id] ?? [])
      house.act(house.find(device)!, "light", "set", { ...look })
    return NONE
  },

  routines([id, what], { method, body }) {
    const { routines } = rules
    const r = routines.find((x) => x.id === Number(id))
    if (id && !r) return missing()
    if (what === "run" && r) {
      r.last_run_at = now()
      return ok({ results: rules.runActions(r.actions) })
    }
    if (method === "DELETE" && r) {
      routines.splice(routines.indexOf(r), 1)
      return NONE
    }
    const input = body() as RoutineInput
    if (r) return ok(Object.assign(r, input, { updated_at: now() }))
    const made = {
      ...input,
      id: rules.newId(),
      last_run_at: null,
      created_at: now(),
      updated_at: now(),
    }
    routines.push(made)
    return ok(made)
  },

  automations([id, what], { method, body }) {
    const all = rules.automations
    if (id === "settings") {
      settings = { ...settings, ...(body() as object) }
      return ok(settings)
    }
    if (id === "order") {
      rules.orderAutomations((body() as { ids: number[] }).ids)
      return NONE
    }
    if (id === "notify-test") return
    const a = all.find((x) => x.id === Number(id))
    if (!id) {
      const made = saved(body() as AutomationInput)
      all.push(made)
      return ok(made)
    }
    if (!a) return missing()
    if (what === "runs") return ok(rules.runs(a))
    if (what === "run") {
      rules.runAutomation(a)
      return ok({
        results: a.actions.map(() => ({ ok: true, error: null })),
        running: false,
      })
    }
    if (what === "enabled") {
      a.enabled = (body() as { enabled: boolean }).enabled
      return ok(a)
    }
    if (method === "DELETE") {
      rules.dropAutomation(a.id)
      return NONE
    }
    return ok(Object.assign(a, saved(body() as AutomationInput, a)))
  },

  timers([id], { body }) {
    if (id) {
      rules.setTimers(rules.timers.filter((x) => x.id !== Number(id)))
      return NONE
    }
    const input = body() as Pick<Timer, "target"> & {
      delay_minutes: number
      command?: ZoneCommand
      label?: string
    }
    const timer: Timer = {
      id: rules.newId(),
      label: input.label ?? w("Minuterie", "Timer", "Temporizador"),
      run_at: now() + input.delay_minutes * 60,
      target: input.target,
      command: input.command ?? {},
      created_by: USER.username,
      created_at: now(),
    }
    rules.setTimers([...rules.timers, timer])
    return ok(timer)
  },

  agenda: (_, { query }) =>
    ok(rules.agenda(query.get("date"), Number(query.get("days")) || 1)),

  presence: (_, { body }) =>
    ok(rules.setPresence((body() as { home: boolean }).home)),

  comfort([what, id], { method, body }) {
    if (what === "apply") {
      const { profile_id } = body() as { profile_id: number | null }
      return ok({ results: [rules.applyComfort(profile_id)] })
    }
    const others = rules.profiles.filter((p) => p.id !== Number(id))
    if (method === "DELETE") {
      rules.setProfiles(others)
      return NONE
    }
    const made = {
      ...(body() as ComfortProfileInput),
      id: Number(id) || rules.newId(),
      automations: [],
      scenes: [],
    }
    rules.setProfiles([...others, made].sort((a, b) => a.id - b.id))
    return ok(made)
  },

  charging([, id], { method, body }) {
    const others = rules.chargeProfiles.filter((p) => p.id !== Number(id))
    if (method === "DELETE") {
      rules.setChargeProfiles(others)
      return NONE
    }
    const made = {
      ...(body() as ChargeProfileInput),
      id: Number(id) || rules.newId(),
      automations: [],
    }
    rules.setChargeProfiles([...others, made].sort((a, b) => a.id - b.id))
    return ok(made)
  },

  shedding(_, { body }) {
    const { enabled, threshold } = body() as {
      enabled: boolean
      threshold?: number
    }
    rules.setShedding({ enabled, ...(threshold ? { threshold } : {}) })
    return ok(rules.shedding())
  },

  energy([what], { method, query }) {
    if (method !== "GET") return
    const days = Number(query.get("days")) || 30
    if (what === "day") return ok(energy.day(query.get("date"), house.named))
    if (what === "days") return ok(energy.lastDays(days, house.named))
    if (what === "period")
      return ok(
        energy.period(
          Math.min(days, energy.DAYS),
          query.get("end"),
          Number(query.get("bucket")) || null,
          house.named
        )
      )
  },

  weather([what], { query }) {
    if (what !== "history") return
    const hours = Number(query.get("hours")) || 24
    return ok(
      Array.from({ length: Math.min(hours, 720) }, (_, i) => {
        const ts = now() - (hours - i) * 3600
        const h = energy.hourOf(ts)
        return [
          ts,
          energy.r1(10.5 + 5.5 * Math.sin(((h - 9) / 24) * 2 * Math.PI)),
        ]
      })
    )
  },

  home([what], { method, body }) {
    if (method === "GET") return missing()
    if (what === "plan" && method === "PUT") {
      const input = body() as { plan: HomePlan }
      homePlan = {
        ...homePlan,
        plan: input.plan,
        revision: homePlan.revision + 1,
      }
      return ok({ ...homePlan, scene })
    }
    // The file made for the mobile app: said kept, so that it is made once.
    if (what === "models") return ok({ id: "demo" })
    if (what === "scene") {
      scene = body() as HomePlanView["scene"]
      return NONE
    }
  },

  sources([id, what], { method }) {
    const s = sources().find((x) => x.id === Number(id))
    if (!s) return
    if (what === "schedules" || what === "diagnostic" || what === "twins")
      return method === "GET"
        ? ok(what === "schedules" ? [] : { devices: [], locals: [] })
        : undefined
    if (what === "refresh") return ok(s)
  },
}

function installation(
  what: string | undefined,
  p: string[],
  { method, query, body }: Asked
): Answer | undefined {
  const { home } = house
  switch (what) {
    case undefined:
      return method === "GET" ? ok(home) : undefined
    case "refresh":
      return ok(home)
    case "position":
      return method === "GET"
        ? ok({ pin: null, city: { latitude: 45.9, longitude: 6.12 } })
        : undefined
    case "trends":
      return ok(
        home.zones.map((z) => ({
          system_id: z.system_id,
          zone_id: z.zone_id,
          points: house
            .zoneHistory(z, 24)
            .filter((_, i) => i % 6 === 0)
            .map((r) => [r.ts, r.room_temp]),
        }))
      )
    case "electricity":
      if (method !== "GET") return
      return ok(
        p[0] === "price"
          ? energy.price(Number(query.get("hours")) || 24)
          : energy.tariff()
      )
    case "menu":
      return changeMenu(p, method, body)
    case "dashboard": {
      const page = query.get("page") ?? "overview"
      if (p[0] === "default") return
      if (method === "PUT") dashboards.set(page, body() as DashboardLayout)
      if (method === "DELETE") dashboards.delete(page)
      const layout = dashboards.get(page) ?? null
      return ok({
        layout,
        source: layout ? "mine" : "generated",
        has_default: false,
        can_set_default: false,
      })
    }
    case "zones": {
      const z = house.zoneAt(Number(p[0]), Number(p[1]))
      if (!z) return missing()
      if (p[2] === "history")
        return ok(
          p[3] === "range"
            ? { oldest: midnight(now(), -energy.DAYS) }
            : house.zoneHistory(z, Number(query.get("hours")) || 24)
        )
      if (p[2] === "daily")
        return ok(house.daily(z, Number(query.get("days")) || 14))
      if (p[2] === "meta") {
        const input = body() as { display_name?: string; group?: string }
        if (input.display_name) z.name = input.display_name
        if (input.group !== undefined) z.group = input.group || null
        return ok(z)
      }
      return ok(house.command(z, body() as ZoneCommand))
    }
  }
}

function changeMenu(
  path: string[],
  method: string,
  body: () => unknown
): Answer {
  const mine = path[0] === "mine"
  const [boards, id] = mine ? path.slice(1) : path
  if (!boards && method === "PUT") {
    const kept = new Map(menu.map((x) => [x.id, x]))
    const others = menu.filter((x) => !!x.mine !== mine)
    const items = (body() as { items: MenuItem[] }).items.map((x) => ({
      ...kept.get(x.id),
      ...x,
    }))
    menu = mine ? [...others, ...items] : [...items, ...others]
  }
  if (boards) {
    if (method === "DELETE") {
      menu = menu.filter((x) => x.id !== id)
      return NONE
    }
    const item = {
      id: id ?? `board_${rules.newId()}`,
      hidden: false,
      board: body() as MenuBoard,
      ...(mine && { mine }),
    }
    menu = id ? menu.map((x) => (x.id === id ? item : x)) : [...menu, item]
    return ok(item)
  }
  return ok({ items: menu, can_edit: true })
}

/** What the live channel says when it opens, then every few seconds. */
export function snapshot() {
  house.tick()
  return { type: "snapshot", installations: [house.home] }
}
