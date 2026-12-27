import type { ReactNode } from "react"
import { Link, Navigate, useNavigate } from "react-router"
import { useQuery } from "@tanstack/react-query"
import { ArrowLeft, Inbox, KeyRound, Loader2, Wrench } from "lucide-react"
import { api } from "@/lib/api"
import { appOrigin } from "@/lib/base"
import { t, tn } from "@/lib/i18n"
import { countOf } from "@/lib/plan-proposal"
import { cn } from "@/lib/utils"
import { PageHeader } from "@/components/app-shell"
import { CopyBlock } from "@/components/copy-block"
import { ChoiceRow, Panel, PanelTitle } from "@/components/home3d/parts"
import { useHomePlan } from "@/components/home3d/use-home"
import { useProposal } from "@/components/home3d/use-proposal"
import { Button } from "@/components/ui/button"
import { WORK } from "./home-3d"

const MESSAGE = t(
  "Voici le plan de ma maison. Trace les murs et les pièces, propose une place pour mes modules, puis envoie le plan à Breezone."
)

/** A plan traced by Claude or ChatGPT, from a photo sent to them. */
export function Home3dAssistantPage() {
  const view = useHomePlan().data
  const navigate = useNavigate()
  const identity = useQuery({
    queryKey: ["node-identity"],
    queryFn: api.identity,
  })
  const proposal = useProposal(5_000).data
  if (view && (!view.can_edit || view.unreadable))
    return <Navigate to="/maison-3d" replace />
  const server = (identity.data?.public_url ?? appOrigin()).replace(/\/+$/, "")
  const count = proposal && countOf(proposal.plan)
  return (
    <>
      <PageHeader
        title={
          <span className="inline-flex items-center gap-2">
            <Button
              variant="ghost"
              size="icon"
              aria-label={t("Retour")}
              onClick={() => navigate(-1)}
            >
              <ArrowLeft />
            </Button>
            {t("Claude ou ChatGPT")}
          </span>
        }
      />
      <div className={cn(WORK, "lg:grid-cols-2")}>
        <Panel>
          <PanelTitle>{t("1. Connecter Breezone")}</PanelTitle>
          <p className="text-sm text-muted-foreground">
            {t(
              "Ajoutez cette adresse aux connecteurs de Claude ou de ChatGPT, avec un jeton d’accès."
            )}
          </p>
          <CopyBlock
            label={t("Adresse du serveur MCP")}
            text={`${server}/mcp`}
          />
          <Button asChild variant="outline" className="self-start">
            <Link to="/settings?tab=devices">
              <KeyRound /> {t("Créer un jeton d’accès")}
            </Link>
          </Button>
          <PanelTitle>{t("2. Envoyer la photo du plan")}</PanelTitle>
          <p className="text-sm text-muted-foreground">
            {t(
              "Joignez une photo par étage, avec ce message et une longueur connue."
            )}
          </p>
          <CopyBlock wrap label={t("Message")} text={MESSAGE} />
          <PanelTitle>{t("3. Vérifier la proposition")}</PanelTitle>
          {count ? (
            <ChoiceRow
              icon={<Inbox className="text-primary" />}
              title={t("Proposition reçue")}
              detail={[
                tn(count.levels, "{n} étage", "{n} étages"),
                tn(count.rooms, "{n} pièce", "{n} pièces"),
                tn(count.devices, "{n} module", "{n} modules"),
              ].join(", ")}
              end={
                <Button asChild size="sm">
                  <Link to="/maison-3d/proposition">{t("Vérifier")}</Link>
                </Button>
              }
            />
          ) : (
            <ChoiceRow
              icon={<Loader2 className="animate-spin" />}
              title={t("En attente de la proposition")}
            />
          )}
          <p className="text-xs text-muted-foreground">
            {t("Rien n’est enregistré avant votre accord.")}
          </p>
        </Panel>
        <Example />
      </div>
    </>
  )
}

const Mine = ({ children }: { children: ReactNode }) => (
  <div className="grid max-w-[85%] gap-2 justify-self-end rounded-2xl bg-muted px-4 py-3">
    {children}
  </div>
)

const Tool = ({ children }: { children: ReactNode }) => (
  <div className="flex items-center gap-2 rounded-xl border px-3 py-2 text-muted-foreground">
    <Wrench className="size-4" aria-hidden /> {children}
  </div>
)

/** What the talk with the assistant looks like. */
function Example() {
  return (
    <section
      aria-label={t("Exemple de conversation")}
      className="overflow-y-auto rounded-3xl border bg-card p-4 text-sm"
    >
      <div className="grid gap-3">
        <h2 className="font-semibold">{t("Exemple")}</h2>
        <Mine>
          <svg
            viewBox="-0.4 -0.4 10.8 8.8"
            className="w-56 rounded-lg bg-white"
            aria-hidden
          >
            <g fill="none" stroke="#26335c" strokeWidth={0.22}>
              <path d="M0 0H10V8H0ZM6 0V4.5M0 4.5H10M3 4.5V8M6.5 4.5V8" />
              <path
                d="M1 8A1 1 0 0 1 2 7V8M3.6 4.5A1 1 0 0 1 4.6 3.5V4.5M7.4 4.5A1 1 0 0 0 8.4 5.5V4.5"
                strokeWidth={0.06}
              />
            </g>
          </svg>
          {MESSAGE} {t("La façade fait 10 m.")}
        </Mine>
        <Tool>{t("Breezone : lire les pièces et les appareils")}</Tool>
        <p>
          {t(
            "Le plan montre 5 pièces. Elles portent les mêmes noms que dans Breezone, sauf « Buanderie », qui n’existe pas encore. La télé est-elle sur le mur du fond du salon ?"
          )}
        </p>
        <Mine>{t("Oui.")}</Mine>
        <Tool>{t("Breezone : proposer un plan")}</Tool>
        <p>
          {t(
            "La proposition est dans Breezone. J’ai signalé la hauteur de l’applique de la salle de bain, dont je ne suis pas sûr."
          )}
        </p>
      </div>
    </section>
  )
}
