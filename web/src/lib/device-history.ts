import { useQueries, useQuery } from "@tanstack/react-query"
import { api, type DeviceHistory, type DeviceView } from "@/lib/api"
import { bucketFor, PERIOD_HOURS, type HistoryPeriod } from "@/lib/periods"

/** The history of several devices over a period, by device, and how far back it goes. */
export function useDeviceHistories(
  devices: Pick<DeviceView, "id">[],
  period: HistoryPeriod
) {
  return useQueries({
    queries: devices.map((d) => ({
      queryKey: ["device-history", d.id, period],
      queryFn: () =>
        api.deviceHistoryOver(d.id, PERIOD_HOURS[period], bucketFor(period)),
      refetchInterval: 5 * 60_000,
    })),
    combine: (all) => {
      const of = new Map<number, DeviceHistory>()
      all.forEach((q, i) => q.data && of.set(devices[i].id, q.data))
      const oldest = [...of.values()]
        .map((h) => h.oldest)
        .filter((v): v is number => typeof v === "number")
      return {
        of,
        loading: all.some((q) => q.isLoading),
        oldest: oldest.length ? Math.min(...oldest) : null,
        /** When they were read (seconds). */
        now: Math.max(0, ...all.map((q) => q.dataUpdatedAt)) / 1000,
      }
    },
  })
}

/** The outdoor temperature over a period; empty when the home has no weather. */
export function useOutdoor(
  period: HistoryPeriod,
  installationId: number | undefined,
  enabled: boolean
) {
  const hours = PERIOD_HOURS[period]
  return (
    useQuery({
      queryKey: ["outdoor", installationId, String(hours)],
      queryFn: () => api.outdoorHistory(hours, installationId),
      enabled,
      staleTime: 10 * 60_000,
    }).data ?? []
  )
}
