import { Link } from "react-router"
import { useQuery } from "@tanstack/react-query"
import { Loader2, PackageOpen } from "lucide-react"
import { dateTime } from "@/lib/format"
import { importApi } from "@/lib/import-home"
import { t, tn } from "@/lib/i18n"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"

/** Settings › Breezone: the import from another box, and what the last one left to do. */
export function ImportCard() {
  const { data: last } = useQuery({
    queryKey: ["import-last"],
    queryFn: importApi.last,
    refetchInterval: (q) => (q.state.data?.running ? 3000 : false),
  })
  const left = last?.tasks.filter((k) => !k.done).length ?? 0
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Importer depuis une autre box domotique")}</CardTitle>
        <CardDescription>
          {t(
            "Reprenez les pièces, les appareils et l'accès aux intégrations d'une autre box, et ajoutez-les à cette maison. Rien n'est remplacé, et l'ancienne box n'est pas modifiée."
          )}
        </CardDescription>
      </CardHeader>
      {last && (
        <CardContent className="text-sm text-muted-foreground">
          {last.running
            ? t("Import en cours…")
            : [
                t("Dernier import le {date}", {
                  date: dateTime(last.started_at),
                }),
                tn(last.devices.found, "{n} appareil", "{n} appareils"),
                left > 0
                  ? tn(left, "{n} chose à faire", "{n} choses à faire")
                  : t("rien à faire"),
              ].join(" · ")}
        </CardContent>
      )}
      <CardFooter className="flex flex-wrap gap-2">
        <Button variant="outline" asChild>
          <Link to={last?.running ? "/import?last=1" : "/import"}>
            {last?.running ? (
              <Loader2 className="animate-spin" />
            ) : (
              <PackageOpen />
            )}
            {last?.running ? t("Suivre l'import") : t("Lancer l'assistant")}
          </Link>
        </Button>
        {last && !last.running && (
          <Button variant="ghost" asChild>
            <Link to="/import?last=1">
              {t("Revoir ce qu'il reste à faire")}
            </Link>
          </Button>
        )}
      </CardFooter>
    </Card>
  )
}
