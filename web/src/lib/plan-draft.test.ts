import { beforeEach, describe, expect, it, vi } from "vitest"
import type { HomePlan } from "./home-plan"
import {
  changeDraft,
  currentDraft as now,
  draftSaved,
  dropDraft,
  openDraft,
  openProposal,
  redoDraft,
  undoDraft,
} from "./plan-draft"

const plan = (w: number): HomePlan => ({
  version: 1,
  site: { w, d: 20, north: 0, items: [] },
  buildings: [],
  devices: [],
})
const wide = (w: number) => (p: HomePlan) => ({
  ...p,
  site: { ...p.site, w },
})
const view = (w: number, revision: number) => ({
  plan: plan(w),
  unreadable: false,
  revision,
  can_edit: true,
})

describe("the draft of the plan", () => {
  it("corrects a proposal, which one save answers", () => {
    openProposal(view(1, 4), plan(2), 7)
    expect(now()).toMatchObject({ dirty: true, revision: 4, proposal: 7 })
    // The plan of the server, read again, does not take its place.
    openDraft(view(1, 4), () => plan(0))
    expect(now()?.plan.site.w).toBe(2)
    const sent = now()!.plan
    changeDraft(wide(3))
    expect(draftSaved(sent, 5)).toBe(false)
    expect(now()).toMatchObject({ revision: 5, dirty: true })
    expect(now()?.proposal).toBeUndefined()
    dropDraft()
  })

  beforeEach(() => dropDraft())

  it("keeps what is not saved when the server is read again", () => {
    openDraft(view(30, 1), () => plan(1))
    changeDraft(wide(40))
    openDraft(view(50, 2), () => plan(1))
    expect(now()).toMatchObject({ revision: 1, dirty: true })
    expect(now()?.plan.site.w).toBe(40)
  })

  it("follows the server while nothing is changed", () => {
    openDraft(view(30, 1), () => plan(1))
    openDraft(view(50, 2), () => plan(1))
    expect(now()).toMatchObject({ revision: 2, dirty: false })
    expect(now()?.plan.site.w).toBe(50)
  })

  it("knows what is left to save once the oldest steps are forgotten", () => {
    openDraft(view(30, 1), () => plan(1))
    for (let i = 0; i < 130; i++) changeDraft(wide(31 + i))
    for (let i = 0; i < 100; i++) undoDraft()
    expect(now()?.past).toHaveLength(0)
    expect(now()?.dirty).toBe(true)
  })

  it("has nothing to save once all is undone", () => {
    openDraft(view(30, 1), () => plan(1))
    changeDraft(wide(40))
    undoDraft()
    expect(now()?.dirty).toBe(false)
  })

  it("does again what was undone, until something else is changed", () => {
    openDraft(view(30, 1), () => plan(1))
    changeDraft(wide(40))
    changeDraft(wide(50))
    undoDraft()
    undoDraft()
    redoDraft()
    expect(now()?.plan.site.w).toBe(40)
    expect(now()?.dirty).toBe(true)
    redoDraft()
    expect(now()?.plan.site.w).toBe(50)
    undoDraft()
    changeDraft(wide(60))
    redoDraft()
    expect(now()?.plan.site.w).toBe(60)
  })

  it("undoes the cuts of the walls, which are nothing to save", () => {
    openDraft(view(30, 1), () => plan(1))
    const cut = { ax: 0 as const, c: 5, at: 3 }
    changeDraft((p) => p, "", { level: "l", cuts: [cut] })
    expect(now()?.dirty).toBe(false)
    changeDraft(wide(40), "", { level: "l", cuts: [] })
    undoDraft()
    expect(now()?.cuts.l).toEqual([cut])
    expect(now()?.plan.site.w).toBe(30)
    undoDraft()
    expect(now()?.cuts.l).toBeUndefined()
  })

  it("keeps what is changed while it is being saved", () => {
    openDraft(view(30, 1), () => plan(1))
    changeDraft(wide(40))
    const sent = now()!.plan
    changeDraft(wide(50))
    expect(draftSaved(sent, 2)).toBe(false)
    expect(now()).toMatchObject({ revision: 2, dirty: true })
    expect(now()?.plan.site.w).toBe(50)
    expect(draftSaved(now()!.plan, 3)).toBe(true)
    expect(now()).toBeNull()
  })

  it("undoes the steps of a button held together", () => {
    vi.useFakeTimers()
    openDraft(view(30, 1), () => plan(1))
    for (const w of [31, 32, 33]) changeDraft(wide(w), "w")
    vi.advanceTimersByTime(5_000)
    changeDraft(wide(60), "w")
    undoDraft()
    expect(now()?.plan.site.w).toBe(33)
    undoDraft()
    expect(now()?.plan.site.w).toBe(30)
    vi.useRealTimers()
  })
})
