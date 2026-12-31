import { useQueryClient } from "@tanstack/react-query"
import { useNavigate } from "react-router"

import { forgetCameraPictures } from "@/components/camera-picture"
import { api } from "@/lib/api"
import { forgetQueries } from "@/lib/query-client"

/** Ends the session of this browser and goes back to the sign-in page. */
export function useLogout() {
  const qc = useQueryClient()
  const navigate = useNavigate()
  return async () => {
    await api.logout()
    forgetQueries(qc)
    forgetCameraPictures()
    navigate("/login")
  }
}
