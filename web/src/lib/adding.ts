import { useMutationState } from "@tanstack/react-query"

/** The product an addition is about, as the search found it. */
export interface Adding {
  driver: string
  host?: string
  device_id?: string | null
}

/** Shared by every way to add a product, whose variables hold an `Adding`. */
export const ADD_PRODUCT = ["add-product"]

export const sameAddition = (a: Adding, b: Adding) =>
  a.driver === b.driver &&
  a.host === b.host &&
  (a.device_id ?? null) === (b.device_id ?? null)

/** Whether a product is being added: known even once the dialog that adds it is closed. */
export function useAdding() {
  const pending = useMutationState({
    filters: { mutationKey: ADD_PRODUCT, status: "pending" },
    select: (m) => m.state.variables as Adding,
  })
  return (p: Adding) => pending.some((a) => sameAddition(a, p))
}
