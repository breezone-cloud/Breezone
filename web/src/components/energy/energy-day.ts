import { useQuery } from "@tanstack/react-query"
import { api } from "@/lib/api"
import { useChosenInstallation } from "@/lib/selected-installation"
import { isoDay } from "./sections"

/**
 * The energy of a day (today by default), costed at the prices of the installation chosen. Every
 * block that shows a day asks it under the same key, so a page asks it once; and only once the
 * installation chosen is known, not a first time without it.
 */
export function useEnergyDay(
  date?: string,
  options: { enabled?: boolean; refetchInterval?: number | false } = {}
) {
  const day = date ?? isoDay(new Date())
  const known = useQuery({
    queryKey: ["status"],
    queryFn: api.status,
  }).isSuccess
  const installation = useChosenInstallation()?.id ?? null
  return useQuery({
    queryKey: ["energy-day", day, installation],
    queryFn: () => api.energyDay(day, installation ?? undefined),
    enabled: known && (options.enabled ?? true),
    refetchInterval: options.refetchInterval,
  })
}
