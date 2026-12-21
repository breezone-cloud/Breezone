// Writes a brotli (.br) and a gzip (.gz) copy next to each text file of the build, once: the
// server sends them as they are to the browsers that accept them, instead of compressing on each
// visit (a NAS has little CPU to spare).
// Usage: node scripts/compress.mjs [dir]   (dist by default)
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { brotliCompressSync, constants, gzipSync } from "node:zlib"

const root = process.argv[2] ?? new URL("../dist/", import.meta.url).pathname
const TEXT = /\.(js|mjs|css|html|svg|json|webmanifest|txt|map)$/
// Below this, the copy saves less than the headers it costs.
const MIN = 1024

let before = 0
let after = 0
const walk = (dir) => {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name)
    if (statSync(p).isDirectory()) walk(p)
    else if (TEXT.test(name)) {
      const data = readFileSync(p)
      if (data.length < MIN) continue
      const br = brotliCompressSync(data, {
        params: {
          [constants.BROTLI_PARAM_QUALITY]: 11,
          [constants.BROTLI_PARAM_SIZE_HINT]: data.length,
        },
      })
      writeFileSync(`${p}.br`, br)
      writeFileSync(`${p}.gz`, gzipSync(data, { level: 9 }))
      before += data.length
      after += br.length
    }
  }
}
walk(root)
const mb = (n) => (n / 1e6).toFixed(2)
console.log(`compressed: ${mb(before)} MB → ${mb(after)} MB with brotli`)
