import { defineConfig } from "@playwright/test"

/* The interface checked in a real Chrome (the one installed: nothing is downloaded), on a
 * Breezone running with its demonstration home:
 *   BREEZONE_DEV_DATA=data/e2e ./scripts/dev.sh --reset --modules
 *   npm run test:e2e
 * Shown on screen, unless CI asks for it hidden. */
export default defineConfig({
  testDir: "e2e",
  timeout: 60_000,
  fullyParallel: false,
  workers: 1,
  reporter: "list",
  use: {
    baseURL: process.env.BREEZONE_E2E_URL ?? "http://localhost:5173",
    channel: "chrome",
    headless: !!process.env.CI,
    locale: "fr-FR",
    colorScheme: "dark",
  },
})
