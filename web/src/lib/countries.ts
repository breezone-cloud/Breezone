import { locale } from "@/lib/i18n"

/** Countries offered for the weather (the others can be added on request). */
export const COUNTRIES = [
  "FR",
  "BE",
  "CH",
  "LU",
  "MC",
  "ES",
  "AD",
  "PT",
  "IT",
  "DE",
  "AT",
  "NL",
  "GB",
  "IE",
  "MA",
  "CA",
]

export const countryName = (code: string) => {
  try {
    return (
      new Intl.DisplayNames([locale()], { type: "region" }).of(code) ?? code
    )
  } catch {
    return code
  }
}
