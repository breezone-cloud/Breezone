import { useQuery } from "@tanstack/react-query"
import { api, type ModuleManifest } from "@/lib/api"

/** The manifests of the modules of this server, by id. */
export function useManifests() {
  const modules = useQuery({
    queryKey: ["modules"],
    queryFn: api.modules,
    staleTime: 60_000,
  })
  return (id: string | undefined): ModuleManifest | undefined =>
    modules.data?.find((m) => m.id === id)?.manifest
}
