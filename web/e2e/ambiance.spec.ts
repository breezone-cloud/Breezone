import { expect, test, type Page } from "@playwright/test"

/* The ambience page of the demonstration home (scripts/dev.sh --modules): its two decks, its
 * table, the speakers and the Hue lights with an entertainment area of a long name. */
const PAGE = "/m/ambiance/ambiance"
// The administrator scripts/dev.sh creates on a new database.
const USER = process.env.BREEZONE_E2E_USER ?? "admin"
const PASSWORD = process.env.BREEZONE_E2E_PASSWORD ?? "motdepasse1"

const WIDTHS = [1024, 1280, 1440, 1920, 2560]
const PANELS = ["Enceintes", "Lumières"] as const

async function signIn(page: Page) {
  await page.goto("/login")
  await page.getByLabel("Identifiant").fill(USER)
  await page.getByLabel("Mot de passe").fill(PASSWORD)
  await page.getByRole("button", { name: "Se connecter" }).click()
  await page.waitForURL((url) => !url.pathname.endsWith("/login"))
}

async function openAmbiance(page: Page) {
  await page.goto(PAGE)
  await expect(page.locator("[data-deck]")).toHaveCount(2)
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
  await signIn(page)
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
  await button("Enceintes").click()
  await expect(button("Enceintes")).toHaveAttribute("aria-pressed", "true")
  await expect(button("Lumières")).toHaveAttribute("aria-pressed", "false")
  await expect(page.locator('[data-drawer="A"]')).toContainText("Enceintes")
  // Pressed again, the button folds the drawer.
  await button("Enceintes").click()
  await expect(page.locator('[data-drawer="A"]')).toHaveCount(0)
  await expect(button("Enceintes")).toHaveAttribute("aria-pressed", "false")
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
