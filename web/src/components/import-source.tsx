import type { ReactNode } from "react"
import { Archive, Database, House } from "lucide-react"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Badge } from "@/components/ui/badge"

/** The boxes a home can be moved from; those to come are shown, not offered. */
export function ImportSources({
  chosen,
  onChoose,
}: {
  chosen?: boolean
  onChoose: () => void
}) {
  const soon = (icon: ReactNode, name: string) => (
    <div className="flex items-start gap-3.5 rounded-2xl border border-border/60 bg-muted/30 p-4 opacity-60">
      <span className="grid size-10 flex-none place-items-center rounded-xl bg-muted text-muted-foreground">
        {icon}
      </span>
      <span className="flex min-w-0 flex-col items-start gap-1.5">
        <span className="font-medium">{name}</span>
        <Badge variant="outline">{t("Bientôt")}</Badge>
      </span>
    </div>
  )
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      <button
        type="button"
        aria-pressed={chosen}
        onClick={onChoose}
        className={cn(
          "flex items-start gap-3.5 rounded-2xl border p-4 text-left transition-colors outline-none hover:border-primary/60 focus-visible:ring-3 focus-visible:ring-ring/50 sm:col-span-2",
          chosen
            ? "border-primary bg-primary/10"
            : "border-border/60 bg-muted/30"
        )}
      >
        <span
          className={cn(
            "grid size-10 flex-none place-items-center rounded-xl",
            chosen ? "bg-primary/20 text-primary" : "bg-muted text-foreground"
          )}
        >
          <Archive className="size-5" />
        </span>
        <span className="min-w-0">
          <span className="block font-medium">Home Assistant</span>
          <span className="block text-sm text-muted-foreground">
            {t(
              "À partir d'une sauvegarde complète (.tar), qui contient aussi l'accès aux intégrations"
            )}
          </span>
        </span>
      </button>
      {soon(<Database className="size-5" />, "Gladys")}
      {soon(<House className="size-5" />, "Jeedom, Homey")}
    </div>
  )
}
