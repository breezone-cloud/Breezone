import { createContext, useContext } from "react"
import type { DeviceView } from "@/lib/api"
import type { HomePlan, PlanBuilding, PlanLevel } from "@/lib/home-plan"
import type { changeDraft, Draft } from "@/lib/plan-draft"
import type { StyleId } from "./styles"

export type EditTab = "land" | "floors" | "rooms" | "furniture" | "devices"

/** What the tabs of the editor share. */
export type Editing = {
  plan: HomePlan
  /** Where the walls of each floor are cut. */
  cuts: Draft["cuts"]
  change: typeof changeDraft
  building: PlanBuilding | null
  level: PlanLevel | null
  /** Chooses a building (its ground floor) or a floor. */
  choose: (id: string) => void
  go: (tab: EditTab) => void
  devices: DeviceView[]
  style: StyleId
}

export const EditContext = createContext<Editing | null>(null)

export function useEditing() {
  const e = useContext(EditContext)
  if (!e) throw new Error("outside the editor of the home")
  return e
}
