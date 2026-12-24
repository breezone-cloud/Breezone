import type { DeviceView } from "@/lib/api"
import { deviceType } from "@/lib/device-icons"

/** What the page « Prises et télécommandes » lists; the menu shows it only when one is there. */
export const isPlug = (d: DeviceView) => deviceType(d).id === "switch"
/** The pads of the ambience table are played from its page, not listed here. */
export const isButton = (d: DeviceView) =>
  d.traits.includes("button@1") && d.source !== "ambiance"
export const isCodeRemote = (d: DeviceView) =>
  d.traits.includes("remote.codes@1")
export const isVacuum = (d: DeviceView) => d.traits.includes("vacuum@1")
export const isFan = (d: DeviceView) => d.traits.includes("fan@1")
export const isTv = (d: DeviceView) => deviceType(d).id === "tv"

export const onPlugsPage = (d: DeviceView) =>
  isPlug(d) ||
  isButton(d) ||
  isCodeRemote(d) ||
  isTv(d) ||
  isVacuum(d) ||
  isFan(d)
