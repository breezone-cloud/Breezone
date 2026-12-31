import { type RefObject, useEffect, useRef, useState } from "react"
import { Link, useNavigate, useSearchParams } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Check, Loader2, Plus, RefreshCw, Smartphone } from "lucide-react"
import { toast } from "sonner"
import { ANDROID_APP_URL, api, currentUser, type FoundProduct } from "@/lib/api"
import { useAdding } from "@/lib/adding"
import { errorText } from "@/lib/format"
import { t, tn } from "@/lib/i18n"
import { fullAddress } from "@/lib/server-address"
import { brand } from "@/lib/brands"
import { domainName } from "@/lib/integration-request"
import { Brand } from "@/components/brand"
import { HomeTab, type SavePlace } from "@/components/home-tab"
import { AddModuleDialog } from "@/components/add-module"
import { ImportSources } from "@/components/import-source"
import { StepRail } from "@/components/step-rail"
import { RoomsTab } from "@/components/rooms-tab"
import { ConnectPhoneDialog } from "@/components/connect-phone"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"

const STEPS = [
  { label: t("Votre compte") },
  { label: t("Votre ancienne box"), note: t("facultatif") },
  { label: t("Votre maison") },
  { label: t("Vos appareils") },
  { label: t("Vos pièces") },
  { label: t("Votre téléphone") },
  { label: t("C'est prêt") },
]

/** Its brand, else the id of its module made readable. */
const brandName = (p: FoundProduct) =>
  brand(p.brand) === p.brand ? domainName(p.brand) : brand(p.brand)

const sameProduct = (a: FoundProduct, b: FoundProduct) =>
  a.driver === b.driver && a.host === b.host

/** What the search found on the local network; each is added by the dialog of the modules. */
function Devices() {
  const qc = useQueryClient()
  const navigate = useNavigate()
  const [adding, setAdding] = useState<FoundProduct | "any" | null>(null)
  const isAdding = useAdding()
  const scan = useQuery({
    queryKey: ["welcome-scan"],
    queryFn: async () => {
      const now = await api.scanProducts()
      // Hardware does not answer every search: one found before stays.
      const before =
        qc.getQueryData<typeof now>(["welcome-scan"])?.products ?? []
      const missed = before.filter(
        (b) => !now.products.some((p) => sameProduct(p, b))
      )
      return { ...now, products: [...now.products, ...missed] }
    },
    staleTime: Infinity,
    retry: false,
  })
  const products = scan.data?.products ?? []
  const again = () => qc.invalidateQueries({ queryKey: ["welcome-scan"] })
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-3">
        <Badge variant="outline" className="gap-2">
          {scan.isFetching ? (
            <>
              <Loader2 className="animate-spin" />
              {t("Recherche sur votre réseau…")}
            </>
          ) : (
            <>
              <span className="size-2 rounded-full bg-success" />
              {tn(
                products.length,
                "Recherche terminée · {n} trouvé",
                "Recherche terminée · {n} trouvés"
              )}
            </>
          )}
        </Badge>
        <Button
          variant="ghost"
          size="sm"
          className="text-primary"
          disabled={scan.isFetching}
          onClick={() => void again()}
        >
          <RefreshCw /> {t("Chercher à nouveau")}
        </Button>
      </div>
      {scan.isError && (
        <p className="text-sm text-destructive">{errorText(scan.error)}</p>
      )}
      {products.length > 0 && (
        <div className="grid gap-3 sm:grid-cols-2">
          {products.map((p) => (
            <div
              key={`${p.driver}-${p.host}-${p.device_id ?? ""}`}
              className="flex items-center gap-3 rounded-2xl bg-muted/50 p-3.5"
            >
              <div className="min-w-0 flex-1">
                <div className="truncate font-medium">{brandName(p)}</div>
                <div className="truncate text-xs text-muted-foreground">
                  {p.model} · {p.host}
                </div>
              </div>
              {p.added ? (
                <Badge variant="outline" className="gap-1 text-success">
                  <Check /> {t("Ajouté")}
                </Badge>
              ) : isAdding(p) ? (
                <Button variant="outline" size="sm" disabled>
                  <Loader2 className="animate-spin" /> {t("Ajout…")}
                </Button>
              ) : p.brand === "airzone" ? (
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() =>
                    navigate("/settings?tab=modules&airzone=cloud")
                  }
                >
                  {t("Connecter")}
                </Button>
              ) : (
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => setAdding(p)}
                >
                  {t("Ajouter")}
                </Button>
              )}
            </div>
          ))}
        </div>
      )}
      {scan.isSuccess && products.length === 0 && (
        <p className="text-sm text-muted-foreground">
          {t("Aucun appareil trouvé sur ce réseau.")}
        </p>
      )}
      <button
        type="button"
        className="flex items-center gap-2 self-start text-sm text-primary hover:underline"
        onClick={() => setAdding("any")}
      >
        <Plus className="size-4" />
        {t("Ajouter un autre appareil")}
      </button>
      {adding && (
        <AddModuleDialog
          open
          product={adding === "any" ? undefined : adding}
          found={products}
          onAdded={(s) =>
            qc.setQueryData<typeof scan.data>(
              ["welcome-scan"],
              (d) =>
                d && {
                  ...d,
                  products: d.products.map((p) =>
                    p.driver === s.driver &&
                    (p.host === s.config.host || p === adding)
                      ? { ...p, added: true }
                      : p
                  ),
                }
            )
          }
          // One added after its dialog was closed leaves alone the dialog of another.
          onClose={() => setAdding((now) => (now === adding ? null : now))}
        />
      )}
    </div>
  )
}

/** The app needs to know where the server is: its public address is asked here, and kept. */
function Phone({ saveRef }: { saveRef: RefObject<SavePlace | null> }) {
  const qc = useQueryClient()
  const [open, setOpen] = useState(false)
  const [typed, setTyped] = useState<string>()
  const username = currentUser()?.username ?? ""
  const identity = useQuery({ queryKey: ["identity"], queryFn: api.identity })
  const saved = identity.data?.public_url ?? ""
  const save = useMutation({
    mutationFn: async () => {
      if (typed === undefined || !identity.data) return
      const url = fullAddress(typed)
      if (url !== saved)
        qc.setQueryData(
          ["identity"],
          await api.saveIdentity(identity.data.name, url || null)
        )
      setTyped(undefined)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  useEffect(() => {
    saveRef.current = () => save.mutateAsync()
    return () => {
      saveRef.current = null
    }
  })
  return (
    <form
      className="flex max-w-md flex-col items-start gap-5"
      onSubmit={(e) => {
        e.preventDefault()
        if (!save.isPending)
          save.mutate(undefined, { onSuccess: () => setOpen(true) })
      }}
    >
      <div className="grid w-full gap-2">
        <Label htmlFor="public-url">{t("Adresse publique (facultatif)")}</Label>
        <Input
          id="public-url"
          value={typed ?? saved}
          disabled={!identity.data}
          inputMode="url"
          autoCapitalize="none"
          autoCorrect="off"
          placeholder="https://breezone.mondomaine.fr"
          onChange={(e) => setTyped(e.target.value)}
        />
        <p className="text-xs text-muted-foreground">
          {t("Sans elle, l'appli ne marche qu'à la maison.")}
        </p>
      </div>
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={!identity.data || save.isPending}>
          {save.isPending ? (
            <Loader2 className="animate-spin" />
          ) : (
            <Smartphone />
          )}
          {t("Afficher le code")}
        </Button>
        <Button variant="outline" asChild>
          <a href={ANDROID_APP_URL} target="_blank" rel="noopener">
            {t("Application Android sur Google Play")}
          </a>
        </Button>
      </div>
      <ConnectPhoneDialog
        username={username}
        open={open}
        onOpenChange={setOpen}
      />
    </form>
  )
}

/** A text only when it helps to decide: the titles speak for themselves. */
const HEADS: (null | { title: string; text?: string })[] = [
  null,
  {
    title: t("Vous avez déjà une box domotique ?"),
    text: t(
      "Breezone reprend ses pièces et ses appareils, sans rien y changer."
    ),
  },
  {
    title: t("Où est la maison ?"),
  },
  {
    title: t("Vos appareils"),
  },
  {
    title: t("Vos pièces"),
  },
  {
    title: t("L'appli sur votre téléphone"),
  },
  {
    title: t("C'est prêt"),
    text: t(
      "Les étapes passées restent dans « Premiers pas », sur la Vue d'ensemble."
    ),
  },
]

/**
 * Taking Breezone in hand, right after the administrator account is made: where the home
 * is, devices, rooms, the app. Every step can be skipped; « Premiers pas » on the overview carries what is left.
 */
export function WelcomePage() {
  const navigate = useNavigate()
  const qc = useQueryClient()
  const [params] = useSearchParams()
  // Back from the import of another box: on with the rest.
  const [step, setStep] = useState(params.get("imported") ? 2 : 1)
  const head = HEADS[step]!
  const last = step === STEPS.length - 1
  const savePlace = useRef<SavePlace | null>(null)
  const next = useMutation({
    mutationFn: async () => savePlace.current?.(),
    // A place that could not be saved says so itself, and stays on screen.
    onSuccess: () => setStep((s) => s + 1),
  })
  const finish = useMutation({
    mutationFn: async () => {
      await qc.invalidateQueries()
    },
    onSettled: () => navigate("/maison", { replace: true }),
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <div className="fz-backdrop flex min-h-svh items-center justify-center p-4">
      <div className="grid w-full max-w-5xl overflow-clip rounded-3xl border border-border/60 bg-card/90 shadow-2xl backdrop-blur-xl md:grid-cols-[240px_1fr]">
        <aside className="hidden flex-col gap-6 border-r bg-sidebar/60 p-6 md:flex">
          <Brand />
          <StepRail steps={STEPS} step={step} />
        </aside>
        <main className="flex min-w-0 flex-col gap-5 p-6 md:p-8">
          <div className="md:hidden">
            <Brand />
          </div>
          <div>
            <div className="text-xs text-muted-foreground">
              {t("Étape {n} sur {total}", {
                n: step + 1,
                total: STEPS.length,
              })}
            </div>
            <h1 className="mt-1.5 font-heading text-2xl font-semibold tracking-tight">
              {head.title}
            </h1>
            {head.text && (
              <p className="mt-1 text-sm text-muted-foreground">{head.text}</p>
            )}
          </div>
          <div className={last ? undefined : "min-h-48"}>
            {step === 1 && (
              <ImportSources
                onChoose={(source) =>
                  navigate(`/import?from=welcome&source=${source}`)
                }
              />
            )}
            {step === 2 && <HomeTab saveRef={savePlace} />}
            {step === 3 && <Devices />}
            {step === 4 && <RoomsTab />}
            {step === 5 && <Phone saveRef={savePlace} />}
          </div>
          <div className="flex flex-wrap items-center justify-between gap-2 border-t pt-5">
            <Button
              variant="ghost"
              disabled={step <= 1}
              onClick={() => setStep((s) => s - 1)}
            >
              {t("Retour")}
            </Button>
            <div className="flex flex-wrap gap-2">
              {!last && (
                <Button variant="ghost" asChild>
                  <Link to="/maison" replace>
                    {t("Terminer plus tard")}
                  </Link>
                </Button>
              )}
              {last ? (
                <Button
                  disabled={finish.isPending}
                  onClick={() => finish.mutate()}
                >
                  {t("Ouvrir Breezone")}
                </Button>
              ) : (
                <Button disabled={next.isPending} onClick={() => next.mutate()}>
                  {step === 1 ? t("Passer cette étape") : t("Continuer")}
                </Button>
              )}
            </div>
          </div>
        </main>
      </div>
    </div>
  )
}
