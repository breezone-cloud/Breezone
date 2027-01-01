import type { APIRoute } from "astro"
import { articleLangs, articleSlug, articlesIn, brandsIn } from "../lib/content"
import { LANGS, type Lang } from "../lib/i18n"

/** Every page in every language, each with its translations. */
export const GET: APIRoute = async ({ site }) => {
  const pages: { path: string; langs: readonly Lang[] }[] = ["", "integrations/", ...(await brandsIn("en")).map((b) => `integrations/${b.data.slug}/`)].map((path) => ({ path, langs: LANGS }))

  const articles = await Promise.all(LANGS.map(async (lang) => ({ lang, slugs: (await articlesIn(lang)).map(articleSlug) })))
  const withArticles = articles.filter((a) => a.slugs.length > 0).map((a) => a.lang)
  if (withArticles.length) pages.push({ path: "articles/", langs: withArticles })
  for (const slug of new Set(articles.flatMap((a) => a.slugs))) pages.push({ path: `articles/${slug}/`, langs: await articleLangs(slug) })

  const address = (lang: Lang, path: string) => new URL(`/${lang}/${path}`, site).href
  const urls = pages.flatMap(({ path, langs }) => {
    const links = langs.map((l) => `<xhtml:link rel="alternate" hreflang="${l}" href="${address(l, path)}"/>`).join("")
    return langs.map((lang) => `<url><loc>${address(lang, path)}</loc>${links}</url>`)
  })
  return new Response(
    `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${urls.join("\n")}\n</urlset>\n`,
    { headers: { "Content-Type": "application/xml" } }
  )
}
