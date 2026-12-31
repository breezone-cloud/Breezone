import type { DeviceView } from "@/lib/api"

/** Whether a device is a measure of the Internet connection, or its button. */
export const isInternet = (d: Pick<DeviceView, "source">) =>
  d.source === "internet"

/** The measures of the Internet connection of the home (the first one, when it has two). */
export function internetDevices(devices: DeviceView[]) {
  const first = devices.find(isInternet)
  if (!first) return null
  const of = (reference: string) =>
    devices.find(
      (d) =>
        isInternet(d) &&
        d.source_id === first.source_id &&
        d.node_id === first.node_id &&
        d.reference === reference
    )
  return {
    online: of("online"),
    response: of("response"),
    download: of("download"),
    upload: of("upload"),
    /** The button that measures the speed. */
    measure: of("measure"),
  }
}

/** The times the connection was down, from the share of each `bucket` it was up. */
export function outages(
  points: [number, number][],
  bucket: number
): { from: number; until: number }[] {
  const out: { from: number; until: number }[] = []
  for (const [ts, share] of points) {
    if (share >= 1) continue
    const last = out.at(-1)
    if (last && last.until >= ts) last.until = ts + bucket
    else out.push({ from: ts, until: ts + bucket })
  }
  return out
}
