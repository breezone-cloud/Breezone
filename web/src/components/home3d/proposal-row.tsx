import { Link } from "react-router"
import { Inbox } from "lucide-react"
import { dateTime } from "@/lib/format"
import { t } from "@/lib/i18n"
import { Button } from "@/components/ui/button"
import { ChoiceRow } from "./parts"
import { useProposal } from "./use-proposal"

/** The plan an assistant sent, waiting to be checked; nothing without one. */
export function ProposalRow() {
  const p = useProposal().data
  if (!p) return null
  return (
    <ChoiceRow
      icon={<Inbox className="text-primary" />}
      title={t("Proposition de plan")}
      detail={[p.from, dateTime(p.sent_at)].filter(Boolean).join(", ")}
      end={
        <Button asChild variant="outline" size="sm">
          <Link to="/maison-3d/proposition">{t("Vérifier")}</Link>
        </Button>
      }
    />
  )
}
