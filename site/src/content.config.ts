import { existsSync, readdirSync, readFileSync } from "node:fs"
import { resolve } from "node:path"
import { defineCollection } from "astro:content"
import { glob, type Loader } from "astro/loaders"
import { z } from "astro/zod"

const DOCS = resolve("../docs/brands")
const REPOSITORY = "https://github.com/breezone-cloud/Breezone/blob/main"
/** Pages of docs/brands about Breezone itself, not a brand. */
const SKIP = new Set(["ambience"])

/** The address of a brand on the site, from the name of its file in docs/brands. */
const address = (file: string) => file.replaceAll("_", "-")

/** The links between the files of docs/brands become links between the pages of the site; the others go to GitHub. */
function link(target: string, lang: string) {
  if (/^(https?:|#|\/)/.test(target)) return target
  const brand = target.match(/^(\w[\w-]*)(?:\.(?:fr|es))?\.md$/)
  if (brand) return `/${lang}/integrations/${address(brand[1])}/`
  return new URL(target, "https://x/docs/brands/").href.replace("https://x", REPOSITORY)
}

/** docs/brands/<brand>[.<lang>].md: a title, a table (modules, connection), then the text. */
const brandsLoader: Loader = {
  name: "brands",
  async load({ store, parseData, renderMarkdown, generateDigest, watcher, logger }) {
    const sync = async () => {
      store.clear()
      for (const file of readdirSync(DOCS)) {
        const [, name, lang = "en"] = file.match(/^([\w-]+)(?:\.(fr|es))?\.md$/) ?? []
        if (!name || SKIP.has(name)) continue
        const source = readFileSync(`${DOCS}/${file}`, "utf8")
        const title = source.match(/^# (.+)$/m)?.[1]
        const [modules, connection] = [...source.matchAll(/^\| (?!\|)[^|]+ \| (.+) \|$/gm)].map((m) => m[1])
        const start = source.indexOf("\n## ")
        const end = source.lastIndexOf("\n---\n")
        if (!title || !modules || !connection || start < 0 || end < start) throw new Error(`docs/brands/${file}: a title, a table of two rows, sections and a last line are expected`)
        const body = source.slice(start, end).trim().replace(/\]\(([^)\s]+)\)/g, (_, to: string) => `](${link(to, lang)})`)
        const id = `${lang}/${address(name)}`
        const data = await parseData({
          id,
          data: { lang, slug: address(name), title, connection, modules: [...modules.matchAll(/`([^`]+)`/g)].map((m) => m[1]) },
        })
        store.set({ id, data, body, digest: generateDigest(source), rendered: await renderMarkdown(body) })
      }
    }
    await sync()
    watcher?.add(DOCS)
    watcher?.on("change", (path) => {
      if (path.startsWith(DOCS)) sync().catch((e) => logger.error(String(e)))
    })
  },
}

const brands = defineCollection({
  loader: brandsLoader,
  schema: z.object({
    lang: z.enum(["fr", "en", "es"]),
    slug: z.string(),
    title: z.string(),
    connection: z.string(),
    modules: z.array(z.string()),
  }),
})

/** src/content/articles/<lang>/<address>.md, see the README there. */
const articles = defineCollection({
  loader: glob({ base: "./src/content/articles", pattern: "{fr,en,es}/*.md" }),
  schema: ({ image }) =>
    z.object({
      title: z.string(),
      description: z.string(),
      date: z.coerce.date(),
      updated: z.coerce.date().optional(),
      cover: image().optional(),
      coverAlt: z.string().default(""),
      brands: z
        .array(z.string().refine((slug) => existsSync(`${DOCS}/${slug}.md`) || existsSync(`${DOCS}/${slug.replaceAll("-", "_")}.md`), { error: "no such brand in docs/brands" }))
        .default([]),
      draft: z.boolean().default(false),
    }),
})

export const collections = { brands, articles }
