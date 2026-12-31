// Asking for the integrations Breezone does not support yet: an e-mail already written, which its
// user reads, changes and sends. Nothing leaves by itself.
import type { ImportMissing } from "@/lib/import-home"
import { t, tn } from "@/lib/i18n"
import { sourceInfo } from "@/lib/import-sources"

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

/** What helps us to understand a problem and to know what people have: numbers and versions only. */
function technical(m: ImportMissing, detail: Detail) {
  const { rooms, devices, ...n } = m.totals
  const of = (understood: number, total: number) =>
    total > 0 ? `${understood}/${total}` : "0"
  return [
    `Breezone : ${[m.breezone, m.system].filter(Boolean).join(" · ")}`,
    `${sourceInfo(m.source).name} : ${m.box_version ?? "?"}`,
    [
      `${t("Pièces")} : ${rooms}`,
      `${t("Appareils")} : ${devices}`,
      `${t("Scènes reprises")} : ${of(n.scenes_understood, n.scenes)}`,
      `${t("Automatisations reprises")} : ${of(n.automations_understood, n.automations)}`,
    ].join(" · "),
    ...(detail.known && m.known.length > 0
      ? [
          "",
          t("Intégrations gérées (module et version, appareils) :"),
          ...m.known.map((k) => {
            const module = k.module
              ? `${k.module} ${k.version ?? ""}`.trim()
              : t("réseau radio")
            const state =
              k.status === "reconnect" ? `, ${t("à reconnecter")}` : ""
            return `- ${k.domain} : ${module}, ${k.devices}${state}`
          }),
        ]
      : []),
    ...(detail.modules && m.modules.length > 0
      ? [
          "",
          `${t("Autres modules installés")} : ${m.modules.map((x) => `${x.id} ${x.version}`).join(", ")}`,
        ]
      : []),
  ]
}

type Detail = { models: boolean; known: boolean; modules: boolean }
const WHOLE: Detail = { models: true, known: true, modules: true }

export function requestText(m: ImportMissing, detail = WHOLE) {
  const lines = m.integrations.flatMap((i) => [
    `- ${domainName(i.domain)} (${i.domain}) · ${tn(i.devices, "{n} appareil", "{n} appareils")}`,
    ...(detail.models && i.models.length > 0
      ? [`  ${i.models.join(", ")}`]
      : []),
  ])
  return [
    t("Bonjour,"),
    "",
    t("Ces intégrations manquent dans Breezone :"),
    "",
    ...lines,
    "",
    t("Informations techniques, pour nous aider :"),
    "",
    ...technical(m, detail),
  ].join("\n")
}

/** Whether the mail program gets less than the message shown. */
export const isShortened = (m: ImportMissing, to: string) =>
  !requestLink(m, to).endsWith(
    encodeURIComponent(requestText(m).replaceAll("\n", "\r\n"))
  )

export function requestLink(m: ImportMissing, to: string) {
  const link = (body: string) =>
    `mailto:${to}?subject=${encodeURIComponent(requestSubject(m))}&body=${encodeURIComponent(body.replaceAll("\n", "\r\n"))}`
  // Too long: without the other modules, then the integrations supported, then the models, then the
  // last ones asked for (those with the fewest devices).
  const none: Detail = { models: false, known: false, modules: false }
  for (const detail of [
    WHOLE,
    { ...WHOLE, modules: false },
    { ...none, models: true },
  ]) {
    const whole = link(requestText(m, detail))
    if (whole.length <= MAX_LINK) return whole
  }
  for (let n = m.integrations.length; n > 1; n--) {
    const short = link(
      requestText({ ...m, integrations: m.integrations.slice(0, n) }, none)
    )
    if (short.length <= MAX_LINK) return short
  }
  return `mailto:${to}?subject=${encodeURIComponent(requestSubject(m))}`
}
