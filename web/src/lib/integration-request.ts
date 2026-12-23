// Asking for the integrations Breezone does not support yet: an e-mail already written, which its
// user reads, changes and sends. Nothing leaves by itself.
import type { ImportMissing } from "@/lib/import-home"
import { t, tn } from "@/lib/i18n"

/** Where the requests go. Empty: nothing is offered. */
export const REQUESTS_TO: string = "contact@breezone.cloud"

/** Over this, some mail programs cut the message or do not open. */
const MAX_LINK = 1900

/** « dreame_vacuum » → « Dreame vacuum » */
export const domainName = (domain: string) => {
  const words = domain.replaceAll("_", " ")
  return words.charAt(0).toUpperCase() + words.slice(1)
}

export function requestSubject(m: ImportMissing) {
  const names = m.integrations.map((i) => domainName(i.domain))
  const shown = names.slice(0, 5).join(", ")
  return t("Demande d'intégrations : {names}", {
    names: names.length > 5 ? `${shown}…` : shown,
  })
}

export function requestText(m: ImportMissing, models = true) {
  const lines = m.integrations.flatMap((i) => [
    `- ${domainName(i.domain)} (${i.domain}) · ${tn(i.devices, "{n} appareil", "{n} appareils")}`,
    ...(models && i.models.length > 0 ? [`  ${i.models.join(", ")}`] : []),
  ])
  return [
    t("Bonjour,"),
    "",
    t("Ces intégrations manquent dans Breezone :"),
    "",
    ...lines,
    "",
    `${t("Venu de")} : Home Assistant ${m.box_version ?? ""}`.trim(),
    `Breezone : ${m.breezone}`,
  ].join("\n")
}

export function requestLink(m: ImportMissing, to: string) {
  const link = (body: string) =>
    `mailto:${to}?subject=${encodeURIComponent(requestSubject(m))}&body=${encodeURIComponent(body.replaceAll("\n", "\r\n"))}`
  const whole = link(requestText(m))
  if (whole.length <= MAX_LINK) return whole
  // Without the models, then without the last ones (those with the fewest devices).
  for (let n = m.integrations.length; n > 1; n--) {
    const short = link(
      requestText({ ...m, integrations: m.integrations.slice(0, n) }, false)
    )
    if (short.length <= MAX_LINK) return short
  }
  return `mailto:${to}?subject=${encodeURIComponent(requestSubject(m))}`
}
