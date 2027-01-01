import en from "../i18n/en.json"
import es from "../i18n/es.json"
import fr from "../i18n/fr.json"

export const LANGS = ["fr", "en", "es"] as const
export type Lang = (typeof LANGS)[number]
export type Texts = Record<keyof typeof fr, string>

const TEXTS: Record<Lang, Texts> = { fr, en, es }

export const texts = (lang: Lang): Texts => TEXTS[lang]

/** A text with its `{name}` replaced. */
export const fill = (text: string, values: Record<string, string | number>) =>
  text.replace(/\{(\w+)\}/g, (_, k: string) => String(values[k]))

export const langPaths = () => LANGS.map((lang) => ({ params: { lang }, props: { lang } }))

export const longDate = (date: Date, lang: Lang) =>
  date.toLocaleDateString(lang, { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" })
