import { resolve } from "node:path"
import tailwindcss from "@tailwindcss/vite"
import react from "@vitejs/plugin-react"
import { readFile } from "node:fs/promises"
import { defineConfig, type Plugin } from "vite"

// In development, the Breezone server runs on :8427 (see scripts/run.sh).
const server = process.env.BREEZONE_DEV_SERVER ?? "http://localhost:8427"

/**
 * What pdf.js loads by itself, under these names, to read the scans of a PDF (JBIG2, JPEG 2000).
 * Without WebAssembly: the content security policy of the server does not allow it.
 */
const pdfDecoders = (): Plugin => ({
  name: "pdf-decoders",
  apply: "build",
  async generateBundle() {
    for (const name of [
      "jbig2_nowasm_fallback.js",
      "openjpeg_nowasm_fallback.js",
    ])
      this.emitFile({
        type: "asset",
        fileName: `pdf/${name}`,
        source: await readFile(
          resolve(import.meta.dirname, "node_modules/pdfjs-dist/wasm", name)
        ),
      })
  },
})

// https://vite.dev/config/
export default defineConfig({
  // Relative to the page's <base>, which the server sets: the app also works under a sub-path
  // of a reverse proxy (https://nas.local/breezone/).
  base: "./",
  plugins: [react(), tailwindcss(), pdfDecoders()],
  resolve: {
    alias: {
      "@": resolve(import.meta.dirname, "./src"),
    },
  },
  server: {
    proxy: {
      "/api": { target: server, ws: true, changeOrigin: true },
      "/health": { target: server },
      // The live view of a camera: its playlist and segments, read by their token.
      "/live": { target: server },
      // The songs of the table of ambience a deck plays in this browser.
      "/media": { target: server },
    },
  },
})
