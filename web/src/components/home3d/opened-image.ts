import type { ImagePlace } from "@/lib/plan-image"
import type { Drawing } from "./read-image"

export type OpenedImage = {
  drawing: Drawing
  /** None: the ground floor of the first building. */
  to?: ImagePlace
  /** It is the one the floor already has, laid again. */
  again?: boolean
}

/** The image being laid: read on a page, laid on another. */
let opened: OpenedImage | null = null

export const openImage = (i: OpenedImage | null) => {
  opened = i
}
export const openedImage = () => opened
