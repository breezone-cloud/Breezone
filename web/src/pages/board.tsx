import { Navigate, useParams } from "react-router"
import { useMenu } from "@/hooks/use-menu"
import type { DashboardPage } from "@/lib/api"
import { Board } from "@/components/overview/board"
import { useHomeData } from "@/components/overview/home-data"

const NOTHING: never[] = []

/** A dashboard added to the menu of the installation, for everyone or by the user for themselves. */
export function BoardPage() {
  const { id } = useParams()
  const menu = useMenu()
  const home = useHomeData()
  const entry = [...menu.all.home, ...menu.all.mine].find(
    (e) => e.board && e.id === id
  )
  if (menu.loading) return null
  // Deleted, or of another installation than the one chosen.
  if (!entry) return menu.reading ? null : <Navigate to="/maison" replace />
  return (
    <Board
      // Nothing being arranged goes from one to the next.
      key={entry.id}
      own
      page={entry.id as DashboardPage}
      title={entry.label}
      data={home.page}
      generated={NOTHING}
      loading={home.loading}
    />
  )
}
