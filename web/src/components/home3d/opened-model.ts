import type { Place } from "@/lib/import-plan"
import type { ModelGroup } from "@/lib/model-import"

/** Where the user was when they chose the file. */
export type Destination = {
  building: string
  place?: Place
  /** The name given to the floor added. */
  name?: string
}

export type OpenedModel = {
  file: string
  groups: ModelGroup[]
  to?: Destination
}

/** The file being imported: read on a page, sorted on another. */
let opened: OpenedModel | null = null

export const openModel = (m: OpenedModel | null) => {
  opened = m
}
export const openedModel = () => opened
