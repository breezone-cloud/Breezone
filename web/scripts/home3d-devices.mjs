// Writes the 3D models of the devices for the mobile app: `node scripts/home3d-devices.mjs <file.glb>`
// (called by mobile/scripts/gen-home3d.mjs).
import { writeFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { createServer } from "vite"

// What the modules ask the browser when they are loaded, and a picture nobody looks at.
Object.defineProperty(globalThis, "localStorage", {
  value: { getItem: () => null, setItem() {} },
})
const drawing = {
  createRadialGradient: () => ({ addColorStop() {} }),
  fillRect() {},
}
globalThis.document ??= {
  documentElement: {},
  querySelector: () => null,
  createElement: () => ({ getContext: () => drawing }),
}
const server = await createServer({
  root: fileURLToPath(new URL("..", import.meta.url)),
  server: { middlewareMode: true, watch: null },
  appType: "custom",
  logLevel: "error",
})
try {
  const { devicesFile } = await server.ssrLoadModule(
    "/src/components/home3d/devices-file.ts"
  )
  const file = devicesFile()
  writeFileSync(process.argv[2], file)
  console.log(`devices.glb: ${Math.round(file.length / 1024)} KB`)
} finally {
  await server.close()
}
