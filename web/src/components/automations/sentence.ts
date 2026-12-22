import type { ChargeRulePlan } from "@/lib/api"
import { t } from "@/lib/i18n"

/** An automation in one sentence, from its summary. */
export function ruleSentence(summary: ChargeRulePlan["summary"]) {
  const when = summary.when.replace(/^(quand|when|cuando)\s+/i, "")
  const then = summary.actions.join(", ")
  const conditions = summary.conditions.join(` ${summary.joined} `)
  const parts = [
    conditions
      ? t("Quand {when}, si {conditions} : {then}", { when, conditions, then })
      : t("Quand {when} : {then}", { when, then }),
  ]
  if (summary.else.length)
    parts.push(t("sinon {else}", { else: summary.else.join(", ") }))
  if (summary.over.length)
    parts.push(t("ensuite {over}", { over: summary.over.join(", ") }))
  return parts.join(" ; ") + "."
}
