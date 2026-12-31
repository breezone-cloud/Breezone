import { QueryClient } from "@tanstack/react-query"

/** The app's cache, also reached outside React (see `expected-state`). */
export const queryClient = new QueryClient({
  defaultOptions: {
    queries: { retry: 1, refetchOnWindowFocus: true, staleTime: 10_000 },
  },
})

/** Forgets what was read for a user. Whether the server is set up stays: the whole application
 * waits for it, and would for ever if it were taken away while it is being read. */
export function forgetQueries(client: QueryClient) {
  client.removeQueries({ predicate: (q) => q.queryKey[0] !== "setup" })
  client.getMutationCache().clear()
}
