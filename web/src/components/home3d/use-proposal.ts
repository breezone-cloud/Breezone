import { useQuery } from "@tanstack/react-query"
import { api } from "@/lib/api"
import { useHomePlan } from "./use-home"

export const PROPOSAL_KEY = ["home-proposal"]

/** The plan an assistant sent, for who may accept it; `null`: none waits. */
export function useProposal(every = 30_000) {
  const canEdit = !!useHomePlan().data?.can_edit
  return useQuery({
    queryKey: PROPOSAL_KEY,
    queryFn: async () => (await api.homeProposal()).proposal,
    enabled: canEdit,
    refetchInterval: every,
  })
}
