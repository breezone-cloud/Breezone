import { useSyncExternalStore } from "react"
import type { Cut, HomePlan, HomePlanView } from "@/lib/home-plan"

// The plan being changed. Kept out of the page: another page seen meanwhile does not lose it.

/** Where the walls of each floor are cut: only while drawing, never saved. */
type Cuts = Record<string, Cut[]>
type Step = { plan: HomePlan; cuts: Cuts }

export type Draft = Step & {
  /** The one of the server it started from. */
  revision: number
  past: Step[]
  /** What was undone, the next one last. */
  future: Step[]
  /** The plan before the changes; `fresh`: the server has none yet. */
  start: HomePlan
  fresh: boolean
  /** The proposal of an assistant it corrects, answered once it is saved. */
  proposal?: number
  /** Something to save. */
  dirty: boolean
}

const MAX_PAST = 100
/** Changes of the same thing that follow one another are undone together. */
const TOGETHER_MS = 1_000

let draft: Draft | null = null
let last = { key: "", at: 0 }
const listeners = new Set<() => void>()

const stepOf = ({ plan, cuts }: Draft): Step => ({ plan, cuts })
const toSave = (d: Draft, plan: HomePlan) => d.fresh || plan !== d.start

const set = (next: Draft | null) => {
  draft = next
  for (const l of listeners) l()
}

const subscribe = (l: () => void) => {
  listeners.add(l)
  return () => void listeners.delete(l)
}

export const currentDraft = () => draft
export const useDraft = () => useSyncExternalStore(subscribe, currentDraft)

/** Starts from the plan of the server, or from `first` when it has none; what is not saved stays. */
export function openDraft(view: HomePlanView, first: () => HomePlan) {
  if (draft && (draft.dirty || draft.revision === view.revision)) return
  last = { key: "", at: 0 }
  const plan = view.plan ?? first()
  set({
    plan,
    start: plan,
    fresh: !view.plan,
    revision: view.revision,
    cuts: {},
    past: [],
    future: [],
    dirty: !view.plan,
  })
}

/** Starts from the plan an assistant proposes, over the one of the server. */
export function openProposal(
  view: HomePlanView,
  plan: HomePlan,
  proposal: number
) {
  last = { key: "", at: 0 }
  set({
    plan,
    start: view.plan ?? plan,
    fresh: !view.plan,
    revision: view.revision,
    proposal,
    cuts: {},
    past: [],
    future: [],
    dirty: true,
  })
}

/**
 * `key`: what is changed, when it changes by small steps (a button held, a slider).
 * `cut`: the cuts of a floor once it is done, undone with it.
 */
export function changeDraft(
  change: (p: HomePlan) => HomePlan,
  key = "",
  cut?: { level: string; cuts: Cut[] }
) {
  if (!draft) return
  const plan = change(draft.plan)
  if (plan === draft.plan && !cut) return
  const now = Date.now()
  const same = key !== "" && key === last.key && now - last.at < TOGETHER_MS
  last = { key, at: now }
  set({
    ...draft,
    plan,
    cuts: cut ? { ...draft.cuts, [cut.level]: cut.cuts } : draft.cuts,
    dirty: toSave(draft, plan),
    past: same ? draft.past : [...draft.past, stepOf(draft)].slice(-MAX_PAST),
    future: [],
  })
}

export function undoDraft() {
  const step = draft?.past.at(-1)
  if (!draft || !step) return
  last = { key: "", at: 0 }
  set({
    ...draft,
    ...step,
    dirty: toSave(draft, step.plan),
    past: draft.past.slice(0, -1),
    future: [...draft.future, stepOf(draft)],
  })
}

export function redoDraft() {
  const step = draft?.future.at(-1)
  if (!draft || !step) return
  last = { key: "", at: 0 }
  set({
    ...draft,
    ...step,
    dirty: toSave(draft, step.plan),
    past: [...draft.past, stepOf(draft)],
    future: draft.future.slice(0, -1),
  })
}

/** `sent` is saved, as this revision. `false`: something changed meanwhile, and stays to save. */
export function draftSaved(sent: HomePlan, revision: number): boolean {
  if (!draft || draft.plan === sent) {
    set(null)
    return true
  }
  set({
    ...draft,
    start: sent,
    fresh: false,
    revision,
    proposal: undefined,
    dirty: true,
  })
  return false
}

export const dropDraft = () => set(null)
