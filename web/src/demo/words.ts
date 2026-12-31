import { lang } from "@/lib/i18n"

/** A text of the demonstration's own data (a name of a room, of a device…), in the language of the page. */
export const w = (fr: string, en: string, es: string) =>
  ({ fr, en, es })[lang()]
