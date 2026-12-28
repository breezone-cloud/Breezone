import { useEffect, useState } from "react"
import { useQueryClient } from "@tanstack/react-query"
import { api } from "@/lib/api"
import type { HomePlanView } from "@/lib/home-plan"
import { attempts } from "./attempts"
import { allRead, useModels } from "./level-models"
import { PLAN_KEY } from "./use-home"

const attempt = attempts(3)
const AGAIN_MS = 60_000

/**
 * The mobile app draws the home from one file: the browser of an administrator makes it, once the
 * plan shows something else than the file the server has.
 */
export function useSendScene(view: HomePlanView | undefined) {
  const client = useQueryClient()
  const plan = view?.can_edit && !view.unreadable ? view.plan : null
  const ready = useModels(plan)
  const sent = view?.scene?.key
  const [failures, setFailures] = useState(0)
  useEffect(() => {
    if (!plan?.buildings.length || !ready || !allRead(plan)) return
    let gone = false
    // The page is drawn first.
    let timer = setTimeout(() => {
      const send = async () => {
        const { sceneFile, sceneKey } = await import("./scene-file")
        const key = sceneKey(plan)
        if (key === sent) return
        const again = await attempt(key, async () => {
          const { id } = await api.sendHomeModel(
            new Blob([await sceneFile(plan)])
          )
          await api.setHomeScene({ model: id, key })
          await client.invalidateQueries({ queryKey: PLAN_KEY })
        })
        if (again && !gone)
          timer = setTimeout(() => setFailures((n) => n + 1), AGAIN_MS)
      }
      send().catch((e) => console.warn("3D home for the app", e))
    }, 2000)
    return () => {
      gone = true
      clearTimeout(timer)
    }
  }, [plan, ready, sent, client, failures])
}
