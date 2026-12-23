import { useQueries, useQuery } from "@tanstack/react-query"
import { api, type TariffView } from "@/lib/api"
import { useChosenInstallation } from "@/lib/selected-installation"

/** The price of electricity now at the installation chosen (none without one). */
export function usePrice() {
  const id = useChosenInstallation()?.id
  return useQuery({
    queryKey: ["price", id],
    queryFn: () => api.price(id!, 24),
    enabled: id !== undefined,
    refetchInterval: 60_000,
  })
}

/** The contract and the prices of the installation chosen. */
export function useTariff() {
  const id = useChosenInstallation()?.id
  return useQuery({
    queryKey: ["tariff", id],
    queryFn: () => api.tariff(id!),
    enabled: id !== undefined,
    staleTime: 5 * 60_000,
  })
}

/** The offers of the suppliers the modules give (for the contract). */
export function useOffers() {
  return useQuery({
    queryKey: ["electricity-offers"],
    queryFn: () => api.electricityOffers(),
    staleTime: 10 * 60_000,
  })
}

/** The modules whose prices the contracts of this server's installations use. */
export function useContractModules(enabled = true): ReadonlySet<string> {
  const status = useQuery({
    queryKey: ["status"],
    queryFn: api.status,
    enabled,
  })
  return useQueries({
    queries: (status.data ?? [])
      .filter((i) => !i.node)
      .map((i) => ({
        queryKey: ["tariff", i.id],
        queryFn: () => api.tariff(i.id),
        staleTime: 5 * 60_000,
        enabled,
      })),
    combine: modulesOf,
  })
}

const modulesOf = (list: { data?: TariffView }[]) =>
  new Set(list.flatMap((q) => q.data?.contract?.module ?? []))
