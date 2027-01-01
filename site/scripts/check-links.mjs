// Every link and picture of the built site that stays on it leads to a file, and to an anchor that exists.
import { existsSync, readFileSync, readdirSync } from "node:fs"
import { join } from "node:path"

const DIST = "dist"
const pages = readdirSync(DIST, { recursive: true }).filter((f) => f.endsWith(".html"))
const ids = new Map(pages.map((f) => [f, new Set([...readFileSync(join(DIST, f), "utf8").matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]))]))
const broken = new Set()

for (const page of pages) {
  for (const [, address] of readFileSync(join(DIST, page), "utf8").matchAll(/\s(?:href|src)="([^"]+)"/g)) {
    const url = new URL(address.replaceAll("&amp;", "&"), `https://breezone.cloud/${page}`)
    if (url.origin !== "https://breezone.cloud" || url.pathname === "/demo/") continue
    const path = decodeURIComponent(url.pathname).slice(1)
    const file = path === "" || path.endsWith("/") ? `${path}index.html` : path
    if (!existsSync(join(DIST, file))) broken.add(`${page}: ${address}`)
    else if (url.hash && !ids.get(file)?.has(decodeURIComponent(url.hash.slice(1)))) broken.add(`${page}: ${address} (no such anchor)`)
  }
}
if (broken.size) {
  console.error([...broken].join("\n"))
  process.exit(1)
}
console.log(`links: ${pages.length} pages checked`)
