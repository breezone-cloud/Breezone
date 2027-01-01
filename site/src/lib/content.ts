import { getCollection, type CollectionEntry } from "astro:content"
import { LANGS, type Lang } from "./i18n"
import { INTEGRATIONS, categoryOf, integrationOf } from "./integrations"

export type Brand = CollectionEntry<"brands">
export type Article = CollectionEntry<"articles">

export const brandsIn = (lang: Lang) => getCollection("brands", ({ data }) => data.lang === lang)

/** The page of an integration: the one named as its module, or else the one that covers the fewest modules. */
export async function pageOf(lang: Lang) {
  const pages = new Map<string, string>()
  const brands = (await brandsIn(lang)).sort((a, b) => a.data.modules.length - b.data.modules.length)
  for (const { data } of brands) {
    for (const module of data.modules) {
      const id = integrationOf(module)?.id ?? module
      if (!pages.has(id) || data.slug === id.replaceAll("_", "-")) pages.set(id, data.slug)
    }
  }
  pages.set("airzone", "airzone")
  const box = pages.get("overkiz")
  if (box) pages.set("energeasy_connect", box)
  const missing = [...INTEGRATIONS.keys()].filter((id) => !pages.has(id))
  if (missing.length) throw new Error(`integrations without a page in docs/brands: ${missing.join(", ")}`)
  return pages
}

/** What gives a brand its logo and its section: its first module, unless it goes through the module of another. */
const LEAD: Record<string, string> = { airzone: "airzone", velux: "klf200", zwave: "zwave" }
export const leadOf = ({ data }: Brand) => LEAD[data.slug] ?? integrationOf(data.modules[0])?.id ?? data.modules[0]
export const sectionOf = (brand: Brand) => (brand.data.slug === "zwave" ? "bridges" : categoryOf(leadOf(brand)))

const split = (id: string) => id.split("/") as [Lang, string]
export const articleLang = (a: Article) => split(a.id)[0]
export const articleSlug = (a: Article) => split(a.id)[1]

/** The articles of a language, newest first. Drafts show in development only. */
export async function articlesIn(lang: Lang) {
  const articles = await getCollection("articles", (a) => articleLang(a) === lang && (import.meta.env.DEV || !a.data.draft))
  return articles.sort((a, b) => b.data.date.getTime() - a.data.date.getTime())
}

/** The languages an article exists in. */
export async function articleLangs(slug: string) {
  const found = await Promise.all(LANGS.map(async (lang) => ((await articlesIn(lang)).some((a) => articleSlug(a) === slug) ? [lang] : [])))
  return found.flat()
}
