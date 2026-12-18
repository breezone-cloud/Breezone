import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { toast } from "sonner"
import { api, type ThreadNetwork } from "@/lib/api"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"

/**
 * The Thread network new Matter devices join, as the Matter module's settings say it: a border
 * router whose network Breezone reads (`thread_border_router`, the API of a radio adapter's), or a
 * network the phone knows (`thread_network`, its identifier: Google's routers give theirs to the
 * phone only).
 */
export type ThreadChoice = { border_router?: string; network?: string }

/** The settings of the choice of a network: the border router's API, else its identifier. */
export function choiceOf(n: Pick<ThreadNetwork, "api" | "id">): ThreadChoice {
  return n.api ? { border_router: n.api } : { network: n.id }
}

/** Gives Matter a Thread network, from the cards that show them (Thread, radios of an adapter). */
export function useMatterThreadChoice() {
  const qc = useQueryClient()
  const sources = useQuery({ queryKey: ["sources"], queryFn: api.sources })
  const matter = sources.data?.find((x) => x.driver === "matter")
  const choose = useMutation({
    mutationFn: (choice: ThreadChoice | null) => {
      if (!matter) throw new Error(t("Ajoutez d'abord le module Matter."))
      const config = { ...matter.config }
      delete config.thread_border_router
      delete config.thread_network
      if (choice?.border_router)
        config.thread_border_router = choice.border_router
      else if (choice?.network) config.thread_network = choice.network
      return api.updateSource(matter.id, {
        driver: matter.driver,
        name: matter.name,
        enabled: matter.enabled,
        config,
      })
    },
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["thread-routes"] })
      qc.invalidateQueries({ queryKey: ["thread-networks"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return { matter, choose }
}
