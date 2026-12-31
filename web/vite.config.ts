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

/** Has the page download the application with its entry, not once the entry has run. */
const preloadStart = (): Plugin => ({
  name: "preload-start",
  apply: "build",
  transformIndexHtml: {
    order: "post",
    handler: (_, { bundle }) =>
      Object.values(bundle ?? {})
        .filter((f) => f.type === "chunk" && f.name === "start")
        .map((f) => ({
          tag: "link",
          attrs: {
            rel: "modulepreload",
            crossorigin: true,
            href: `./${f.fileName}`,
          },
          injectTo: "head",
        })),
  },
})

/** Where the demonstration of the site is published (https://breezone.cloud/demo/). */
const DEMO_PATH = "/demo/"

/** The `<base>` the server sets in the page: nobody does it for the demonstration. */
const demoPage = (): Plugin => ({
  name: "demo-page",
  apply: (_, { mode, command }) => mode === "demo" && command === "build",
  transformIndexHtml: () => [
    { tag: "base", attrs: { href: DEMO_PATH }, injectTo: "head-prepend" },
  ],
})

// https://vite.dev/config/
export default defineConfig(({ mode }) => ({
  // Relative to the page's <base>, which the server sets: the app also works under a sub-path
  // of a reverse proxy (https://nas.local/breezone/).
  base: "./",
  plugins: [react(), tailwindcss(), pdfDecoders(), preloadStart(), demoPage()],
  build: {
    outDir: mode === "demo" ? "dist-demo" : "dist",
    rolldownOptions: {
      output: {
        codeSplitting: {
          // The application and all it imports in one file: shared with the pages loaded on demand,
          // it would be cut into some eighty small ones. The entry it waits for stays apart.
          groups: [
            { name: "entry", tags: ["$initial"], priority: 2 },
            { name: "start", test: /\/src\/start\.tsx$/, priority: 1 },
          ],
        },
      },
    },
  },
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
}))
