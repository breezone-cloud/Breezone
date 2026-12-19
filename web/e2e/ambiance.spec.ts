import {
  expect,
  test as base,
  type APIRequestContext,
  type BrowserContext,
  type Page,
} from "@playwright/test"

/* The ambience page of the demonstration home (scripts/dev.sh --modules): its two decks, its
 * table, the speakers and the Hue lights with an entertainment area of a long name. */
const PAGE = "/m/ambiance/ambiance"
// The administrator scripts/dev.sh creates on a new database.
const USER = process.env.BREEZONE_E2E_USER ?? "admin"
const PASSWORD = process.env.BREEZONE_E2E_PASSWORD ?? "motdepasse1"

/* Signed in once for all the tests, in one browser context: the server refuses a burst of sign-ins,
 * and a refresh token serves once (a saved session would be stale by the second test). */
const test = base.extend<object, { signedIn: BrowserContext }>({
  signedIn: [
    async ({ browser }, provide) => {
      const context = await browser.newContext({
        baseURL: process.env.BREEZONE_E2E_URL ?? "http://localhost:5173",
        locale: "fr-FR",
        colorScheme: "dark",
      })
      const page = await context.newPage()
      await page.goto("/login")
      await page.getByLabel("Identifiant").fill(USER)
      await page.getByLabel("Mot de passe").fill(PASSWORD)
      await page.getByRole("button", { name: "Se connecter" }).click()
      await page.waitForURL((url) => !url.pathname.endsWith("/login"))
      await page.close()
      await provide(context)
      await context.close()
    },
    { scope: "worker" },
  ],
  page: async ({ signedIn }, provide) => {
    const page = await signedIn.newPage()
    await provide(page)
    await page.close()
  },
})

const WIDTHS = [1024, 1280, 1440, 1920, 2560]
const PANELS = ["Pièces", "Lumières"] as const
// Where this browser keeps whether the page shows its table and its lights (src/lib/ambiance-view.ts).
const TABLE_KEY = "breezone.ambiance.table"

/** The page with its table and its lights. */
async function openAmbiance(page: Page) {
  await page.evaluate((key) => localStorage.setItem(key, "1"), TABLE_KEY)
  await page.goto(PAGE)
  await expect(page.locator("[data-deck]")).toHaveCount(2)
}

/** The page folded: one plain player per deck, as a browser first sees it. */
async function openFolded(page: Page) {
  await page.evaluate((key) => localStorage.removeItem(key), TABLE_KEY)
  await page.goto(PAGE)
  await expect(page.locator("[data-player]")).toHaveCount(2)
}

/** The API as the administrator, to set the home up around a test. */
async function admin(request: APIRequestContext) {
  const login = await request.post("/api/auth/login", {
    data: { username: USER, password: PASSWORD, device_name: "e2e" },
  })
  expect(login.ok()).toBeTruthy()
  const { access_token } = await login.json()
  const headers = { Authorization: `Bearer ${access_token}` }
  return {
    remove: async (path: string) => {
      await request.delete(path, { headers })
    },
    get: async <T>(path: string): Promise<T> =>
      (await request.get(path, { headers })).json(),
    send: async <T>(
      method: "POST" | "PUT",
      path: string,
      data: unknown
    ): Promise<T> => {
      const r = await request.fetch(path, { method, headers, data })
      expect(r.ok(), `${method} ${path}: ${r.status()}`).toBeTruthy()
      return r.json()
    },
  }
}

/** What of a deck or of its drawer shows outside it (not clipped by a part that scrolls or hides),
 * and whether the decks, the drawers beside them and the table overlap one another. */
function layoutFaults(page: Page) {
  return page.evaluate(() => {
    const faults: string[] = []
    const rect = (e: Element) => e.getBoundingClientRect()
    const name = (e: Element) =>
      `${e.tagName.toLowerCase()} « ${(e.getAttribute("aria-label") ?? e.textContent ?? "").trim().slice(0, 40)} »`
    const decks = [...document.querySelectorAll<HTMLElement>("[data-deck]")]
    // A drawer over or under its deck is inside it; beside it, it is a box of its own.
    const drawers = [
      ...document.querySelectorAll<HTMLElement>("[data-drawer]"),
    ].filter((e) => !e.closest("[data-deck]"))
    const mixer = document.querySelector("[data-mixer]")
    const boxes = [...decks, ...drawers, ...(mixer ? [mixer] : [])]
    for (let i = 0; i < boxes.length; i++)
      for (let j = i + 1; j < boxes.length; j++) {
        const [a, b] = [rect(boxes[i]), rect(boxes[j])]
        const x = Math.min(a.right, b.right) - Math.max(a.left, b.left)
        const y = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top)
        if (x > 1 && y > 1)
          faults.push(`${name(boxes[i])} recouvre ${name(boxes[j])}`)
      }
    const clipped = (e: Element, deck: Element) => {
      for (let p = e.parentElement; p && p !== deck; p = p.parentElement) {
        const s = getComputedStyle(p)
        if (s.overflowX !== "visible" || s.overflowY !== "visible") return true
      }
      return false
    }
    for (const deck of [...decks, ...drawers]) {
      const d = rect(deck)
      for (const e of deck.querySelectorAll("*")) {
        const r = rect(e)
        if (!r.width || !r.height || clipped(e, deck)) continue
        if (getComputedStyle(e).visibility === "hidden") continue
        if (r.left < d.left - 1 || r.right > d.right + 1)
          faults.push(
            `${deck.dataset.deck ? "platine" : "tiroir"} ${deck.dataset.deck ?? deck.dataset.drawer} : ${name(e)} dépasse de ${Math.round(Math.max(d.left - r.left, r.right - d.right))} px`
          )
      }
    }
    const root = document.scrollingElement!
    if (root.scrollWidth > window.innerWidth + 1)
      faults.push(`la page défile en largeur (${root.scrollWidth} px)`)
    return faults
  })
}

test.beforeEach(async ({ page }) => {
  // The page of the app, to reach its storage before the ambience page opens.
  await page.goto("/")
})

for (const width of WIDTHS) {
  test(`à ${width} px, rien ne déborde des platines, quel que soit le panneau ouvert`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 1100 })
    await openAmbiance(page)
    for (const panel of PANELS) {
      for (const deck of ["A", "B"]) {
        const button = page
          .locator(`[data-deck="${deck}"]`)
          .getByRole("button", { name: panel, exact: true })
        await button.click()
        await expect(button).toHaveAttribute("aria-pressed", "true")
      }
      expect(await layoutFaults(page), `panneau ${panel}`).toEqual([])
    }
    // The playlists open too, beside, over or under the decks as the width allows.
    for (const deck of ["A", "B"])
      await page
        .locator(`[data-deck="${deck}"]`)
        .getByRole("button", { name: "Playlist", exact: true })
        .click()
    expect(await layoutFaults(page), "playlists ouvertes").toEqual([])
  })
}

test("le panneau Lumières garde le nom d'une zone de divertissement dans son tiroir", async ({
  page,
}) => {
  await page.setViewportSize({ width: 2560, height: 1400 })
  await openAmbiance(page)
  const deck = page.locator('[data-deck="A"]')
  await deck.getByRole("button", { name: "Lumières", exact: true }).click()
  const drawer = page.locator('[data-drawer="A"]')
  const area = drawer.getByText("Coin télé et canapé du salon")
  await expect(area).toBeVisible()
  const [a, d] = await Promise.all([area.boundingBox(), drawer.boundingBox()])
  expect(a!.width).toBeGreaterThan(40)
  expect(a!.x + a!.width).toBeLessThanOrEqual(d!.x + d!.width)
})

test("chaque bouton du côté d'une platine montre ce qu'il fait", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1920, height: 1100 })
  await openAmbiance(page)
  for (const letter of ["A", "B"]) {
    const deck = page.locator(`[data-deck="${letter}"]`)
    for (const label of [...PANELS, "Playlist"]) {
      const button = deck.getByRole("button", { name: label, exact: true })
      if ((await button.getAttribute("aria-pressed")) === "true")
        await button.click()
      await button.click()
      await expect(button, `${label} de la platine ${letter}`).toHaveAttribute(
        "aria-pressed",
        "true"
      )
    }
    // The library shows under the console: no button leads to it.
    await expect(
      deck.getByRole("button", { name: "Musique", exact: true })
    ).toHaveCount(0)
  }
  await expect(page.locator("#ambiance-library")).toBeVisible()
})

test("un seul panneau à la fois, dans le tiroir de la platine", async ({
  page,
}) => {
  await page.setViewportSize({ width: 2560, height: 1400 })
  await openAmbiance(page)
  const deck = page.locator('[data-deck="A"]')
  const button = (name: string) =>
    deck.getByRole("button", { name, exact: true })
  await button("Lumières").click()
  await button("Pièces").click()
  await expect(button("Pièces")).toHaveAttribute("aria-pressed", "true")
  await expect(button("Lumières")).toHaveAttribute("aria-pressed", "false")
  await expect(page.locator('[data-drawer="A"]')).toContainText("Pièces")
  // Pressed again, the button folds the drawer.
  await button("Pièces").click()
  await expect(page.locator('[data-drawer="A"]')).toHaveCount(0)
  await expect(button("Pièces")).toHaveAttribute("aria-pressed", "false")
})

test("le son reste à côté du transport, quel que soit le tiroir", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1920, height: 1100 })
  await openAmbiance(page)
  const deck = page.locator('[data-deck="A"]')
  await expect(
    deck.getByRole("button", { name: "Son", exact: true })
  ).toHaveCount(0)
  for (const panel of [...PANELS, "Playlist"]) {
    await deck.getByRole("button", { name: panel, exact: true }).click()
    await expect(deck.getByRole("button", { name: /^Graves/ })).toBeVisible()
  }
})

test("une platine montre une seule rangée de pads", async ({ page }) => {
  await page.setViewportSize({ width: 2560, height: 1400 })
  await openAmbiance(page)
  for (const letter of ["A", "B"]) {
    const pads = page
      .locator(`[data-deck="${letter}"]`)
      .getByRole("button", { name: /^\+ Pad \d$/ })
    await expect(pads).toHaveCount(4)
    const tops = await pads.evaluateAll((list) =>
      list.map((e) => Math.round(e.getBoundingClientRect().top))
    )
    expect(new Set(tops).size).toBe(1)
  }
})

test("repliée, la page montre un lecteur par platine, sans table ni lumières", async ({
  page,
}) => {
  await openFolded(page)
  await expect(page.locator("[data-deck]")).toHaveCount(0)
  await expect(page.locator("[data-mixer]")).toHaveCount(0)
  for (const letter of ["A", "B"]) {
    const player = page.locator(`[data-player="${letter}"]`)
    for (const name of ["Précédent", "Suivant", "Pièce"])
      await expect(player.getByRole("button", { name })).toBeVisible()
    await expect(
      player.getByRole("slider", { name: `Volume de la platine ${letter}` })
    ).toBeVisible()
  }
  // The library stays, under the players.
  await expect(page.getByText("charger sur la platine A ou B")).toBeVisible()
  const table = page.getByRole("switch", { name: "Table et lumières" })
  await table.click()
  await expect(page.locator("[data-deck]")).toHaveCount(2)
  await expect(page.locator("[data-player]")).toHaveCount(0)
  // Kept by this browser.
  await page.reload()
  await expect(page.locator("[data-deck]")).toHaveCount(2)
  await page.getByRole("switch", { name: "Table et lumières" }).click()
  await expect(page.locator("[data-player]")).toHaveCount(2)
})

for (const width of [390, 1024, 1440]) {
  test(`à ${width} px, les lecteurs repliés tiennent dans la page`, async ({
    page,
  }) => {
    await page.setViewportSize({ width, height: 1000 })
    await openFolded(page)
    await page
      .locator('[data-player="A"]')
      .getByRole("button", { name: "Pièce" })
      .click()
    const faults = await page.evaluate(() => {
      const out: string[] = []
      for (const p of document.querySelectorAll<HTMLElement>("[data-player]")) {
        const box = p.getBoundingClientRect()
        for (const e of p.querySelectorAll("*")) {
          const r = e.getBoundingClientRect()
          if (!r.width || e.closest("[data-rooms-popover]")) continue
          if (r.left < box.left - 1 || r.right > box.right + 1)
            out.push(
              `${p.dataset.player} : ${(e.textContent ?? e.tagName).slice(0, 30)}`
            )
        }
      }
      const root = document.scrollingElement!
      if (root.scrollWidth > window.innerWidth + 1)
        out.push(`la page défile en largeur (${root.scrollWidth} px)`)
      return out
    })
    expect(faults).toEqual([])
  })
}

test("une platine joue dans une pièce, prise à l'autre platine", async ({
  page,
  request,
}) => {
  const api = await admin(request)
  type Device = {
    id: number
    name: string
    kind: string
    room_id: number | null
    state: Record<string, unknown>
  }
  const speakers = (await api.get<Device[]>("/api/devices")).filter(
    (d) => d.kind === "media.player" && !((d.state?.streams as number) > 1)
  )
  expect(
    speakers.length,
    "the demonstration home has speakers"
  ).toBeGreaterThan(0)
  const room = await api.send<{ id: number; name: string }>(
    "POST",
    "/api/rooms",
    {
      name: `Pièce de test ${Date.now() % 100000}`,
      position: 99,
    }
  )
  await api.send("PUT", `/api/devices/${speakers[0].id}`, { room_id: room.id })
  await openFolded(page)
  const pick = async (letter: "A" | "B") => {
    const player = page.locator(`[data-player="${letter}"]`)
    await player.getByRole("button", { name: "Pièce", exact: true }).click()
    const popover = page.locator(`[data-rooms-popover="${letter}"]`)
    const box = popover.getByRole("checkbox", { name: new RegExp(room.name) })
    await box.click()
    await expect(box).toHaveAttribute("aria-checked", "true", {
      timeout: 10_000,
    })
    await popover.getByRole("button", { name: "Fermer" }).click()
    await expect(player.getByRole("button", { name: room.name })).toBeVisible()
  }
  await pick("A")
  // Taken by deck B, the room leaves deck A.
  await pick("B")
  await expect(
    page.locator('[data-player="A"]').getByRole("button", { name: room.name })
  ).toHaveCount(0, { timeout: 10_000 })
  // Given back: the room off deck B.
  await page
    .locator('[data-player="B"]')
    .getByRole("button", { name: room.name })
    .click()
  await page
    .locator('[data-rooms-popover="B"]')
    .getByRole("checkbox", { name: new RegExp(room.name) })
    .click()
  await expect(
    page.locator('[data-player="B"]').getByRole("button", { name: room.name })
  ).toHaveCount(0, { timeout: 10_000 })
  // The speaker goes back to its room, for the other tests.
  await api.send("PUT", `/api/devices/${speakers[0].id}`, {
    room_id: speakers[0].room_id,
  })
  await api.remove(`/api/rooms/${room.id}`)
})

test("replier la page ramène le crossfader au milieu", async ({
  page,
  request,
}) => {
  const api = await admin(request)
  type Device = {
    id: number
    source: string
    reference: string
    state: Record<string, unknown>
  }
  const mixer = async () =>
    (await api.get<Device[]>("/api/devices")).find(
      (d) => d.source === "ambiance" && d.reference === "table"
    )!
  const table = await mixer()
  await api.send("POST", `/api/devices/${table.id}/actions`, {
    trait: "audio.mixer",
    action: "set",
    params: { crossfader: 20 },
  })
  await openAmbiance(page)
  await page.getByRole("switch", { name: "Table et lumières" }).click()
  await expect(page.locator("[data-player]")).toHaveCount(2)
  await expect
    .poll(async () => (await mixer()).state.crossfader, { timeout: 10_000 })
    .toBe(50)
})

test("la bibliothèque parcourt la musique de Plex et la charge sur une platine", async ({
  page,
  request,
}) => {
  const api = await admin(request)
  type Device = {
    id: number
    source: string
    reference: string
    room_id: number | null
    state: Record<string, unknown>
  }
  const devices = () => api.get<Device[]>("/api/devices")
  const all = await devices()
  const deck = all.find(
    (d) => d.source === "ambiance" && d.reference === "deck_a"
  )!
  const sonos = all.find((d) => d.source === "sonos")!
  // Deck A plays in a room holding the speaker of the demonstration home.
  const rooms = await api.get<{ id: number }[]>("/api/rooms")
  const room = sonos.room_id ?? rooms[0].id
  if (sonos.room_id !== room)
    await api.send("PUT", `/api/devices/${sonos.id}`, { room_id: room })
  if (
    !((deck.state?.rooms as string[] | undefined) ?? []).includes(String(room))
  )
    await api.send("POST", `/api/devices/${deck.id}/actions`, {
      trait: "audio.deck",
      action: "toggle_room",
      params: { room },
    })
  await openFolded(page)
  await page.getByRole("button", { name: /^Plex · / }).click()
  const library = page.locator("[data-catalog]")
  await library.getByRole("button", { name: "Albums" }).first().click()
  await expect(library.getByText("Nuits claires")).toBeVisible()
  // The covers come through Breezone: a page over https shows them, and the address of the music
  // server and its token stay out of the page.
  const cover = library.locator("img").first()
  await expect(cover).toHaveAttribute("src", /^\/media\/relay\//)
  await expect
    .poll(() => cover.evaluate((i: HTMLImageElement) => i.naturalWidth))
    .toBeGreaterThan(0)
  expect(await page.content()).not.toContain("X-Plex-Token")
  // « A » under the album adds its tracks to deck A.
  const album = library
    .locator("div.min-w-0", { hasText: "Nuits claires" })
    .first()
  await album.getByRole("button", { name: "A", exact: true }).click()
  await expect
    .poll(
      async () =>
        ((await devices()).find((d) => d.id === deck.id)!.state.queue as
          string[] | undefined) ?? [],
      { timeout: 15_000 }
    )
    .toEqual(
      expect.arrayContaining(["Lueurs du soir", "Ciel d'encre", "Veilleuse"])
    )
  // The deck shows the artist and the cover of the track it plays, given with it.
  const player = page.locator('[data-player="A"]')
  await expect(player.getByText(/Lumen/)).toBeVisible({ timeout: 15_000 })
  const playing = player.locator("img")
  await expect(playing).toHaveAttribute("src", /^\/media\/relay\//)
  await expect
    .poll(() => playing.evaluate((i: HTMLImageElement) => i.naturalWidth))
    .toBeGreaterThan(0)
  // A search finds a track.
  await page.getByPlaceholder(/^Chercher dans Plex/).fill("embruns")
  await expect(library.getByText("Embruns", { exact: true })).toBeVisible({
    timeout: 10_000,
  })
  await api.send("PUT", `/api/devices/${sonos.id}`, {
    room_id: sonos.room_id,
  })
})
