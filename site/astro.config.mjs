import tailwindcss from "@tailwindcss/vite"
import { defineConfig } from "astro/config"

export default defineConfig({
  site: "https://breezone.cloud",
  trailingSlash: "always",
  // The demonstration of the web UI (web/src/demo) is added under /demo/ by the Pages workflow.
  vite: { plugins: [tailwindcss()] },
})
