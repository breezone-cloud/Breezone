import { useState, type ReactNode } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { ExternalLink, Loader2, RefreshCw, Search } from "lucide-react"
import { toast } from "sonner"
import { api, type DeviceView, type ThreadNetwork } from "@/lib/api"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import type { MeshNode } from "@/lib/network"
import { cn } from "@/lib/utils"
import { choiceOf, useMatterThreadChoice } from "@/components/thread-choice"
import { Button } from "@/components/ui/button"
import { Input } from "@/components/ui/input"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"

const GUIDE = "https://github.com/breezone-cloud/Breezone/blob/main/docs/brands/matter.md#installation-alpha"

/** A network of devices on IP (Wi-Fi, Ethernet, Thread), where Thread devices can be: not a Zigbee nor a Z-Wave one. */
export function holdsThread(gateway: DeviceView) {
  const nodes = gateway.state?.nodes
  return (
    Array.isArray(nodes) &&
    !nodes.some(
      (n) =>
        typeof n === "object" &&
        n !== null &&
        ["zigbee", "zwave"].includes(String((n as MeshNode).network))
    )
  )
}

/** How long the route is still valid; nothing for one that does not end (kept as long as it is announced). */
function left(seconds: number | null) {
  if (seconds === null) return null
  if (seconds < 60) return t("Valable encore {n} s", { n: seconds })
  return t("Valable encore {n} min", { n: Math.round(seconds / 60) })
}

/** Whether two border routers heard are of the same network. */
function same(a: ThreadNetwork, b: ThreadNetwork) {
  if (a.id && b.id) return a.id === b.id
  if (a.api && b.api) return a.api === b.api
  return a.name === b.name && a.network === b.network
}

/** One line of a network heard without a route: its name, its border routers, whose it is. */
function describe(n: ThreadNetwork) {
  return [
    n.network && t("Réseau « {name} »", { name: n.network }),
    n.routers > 1 && t("{n} routeurs de bordure", { n: n.routers }),
    !n.api && t("réseau que le téléphone connaît"),
  ]
    .filter(Boolean)
    .join(" · ")
}

/** A box of the card: a choice for Matter when it can be chosen, else a plain box. */
function Choice({
  checked,
  onPick,
  disabled,
  children,
}: {
  checked: boolean
  onPick?: () => void
  disabled?: boolean
  children: ReactNode
}) {
  const box = "grid content-start gap-1 rounded-2xl border p-3 text-left"
  if (!onPick) return <div className={box}>{children}</div>
  return (
    <button
      type="button"
      role="radio"
      aria-checked={checked}
      disabled={disabled}
      onClick={() => !checked && onPick()}
      className={cn(
        box,
        "transition-colors disabled:opacity-60",
        checked
          ? "border-transparent bg-primary/12 ring-2 ring-primary"
          : "hover:bg-muted/60"
      )}
    >
      {children}
    </button>
  )
}

/**
 * The Thread networks of the home: the routes from this host to each, and, when a Matter module
 * is there, the choice of the one new devices join (a network heard, the phone's, or another
 * border router by its address), applied at once.
 */
export function ThreadCard() {
  const qc = useQueryClient()
  const { matter, choose } = useMatterThreadChoice()
  const thread = useQuery({
    queryKey: ["thread-routes"],
    queryFn: api.threadRoutes,
    refetchInterval: 60_000,
    retry: false,
  })
  const networks = useQuery({
    queryKey: ["thread-networks"],
    queryFn: () => api.threadNetworks(),
    enabled: !!matter,
    refetchOnWindowFocus: false,
  })
  const search = useMutation({
    mutationFn: async () => {
      qc.setQueryData(["thread-networks"], await api.threadNetworks(true))
      await thread.refetch()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const [typing, setTyping] = useState<string | null>(null)
  const data = thread.data
  if (!data) return null
  const routes = data.routes
  const state = !data.available ? "off" : routes.length ? "ok" : "none"
  const config = matter?.config ?? {}
  const chosenApi =
    typeof config.thread_border_router === "string"
      ? config.thread_border_router
      : ""
  const chosenId =
    typeof config.thread_network === "string" ? config.thread_network : ""
  const heard = networks.data ?? []
  const unrouted = heard.filter(
    (n) =>
      (n.api || n.id) &&
      !routes.some((r) => r.border_router && same(r.border_router, n))
  )
  const known = [
    ...routes.flatMap((r) => (r.border_router ? [r.border_router] : [])),
    ...heard,
  ]
  const other =
    typing !== null || (!!chosenApi && !known.some((n) => n.api === chosenApi))
  const none = !chosenApi && !chosenId && typing === null
  const pick = (n: ThreadNetwork) =>
    n.api || n.id
      ? () => {
          setTyping(null)
          choose.mutate(choiceOf(n))
        }
      : undefined
  const choosing = !!matter
  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row items-start justify-between gap-3">
        <div className="grid flex-1 gap-1.5">
          <CardTitle>{t("Réseau Thread")}</CardTitle>
          <CardDescription>
            {choosing
              ? t(
                  "Choisissez le réseau que rejoignent les nouveaux appareils Matter. Breezone donne ce réseau à l'appli au moment d'ajouter un appareil ; il ne le garde nulle part."
                )
              : t(
                  "Les appareils Thread passent par le routeur de bordure de la maison."
                )}
          </CardDescription>
        </div>
        <div className="flex shrink-0 flex-wrap items-center justify-end gap-2">
          <span className="inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs">
            <span
              className={cn(
                "size-2 rounded-full",
                state === "ok"
                  ? "bg-emerald-500"
                  : state === "none"
                    ? "bg-amber-500"
                    : "bg-muted-foreground"
              )}
            />
            {state === "ok"
              ? t("Joignable")
              : state === "none"
                ? t("Aucune route")
                : t("Service arrêté")}
          </span>
          {choosing && (
            <Button
              size="sm"
              variant="outline"
              disabled={search.isPending}
              onClick={() => search.mutate()}
            >
              {search.isPending ? (
                <Loader2 className="animate-spin" />
              ) : (
                <Search />
              )}
              {t("Rechercher")}
            </Button>
          )}
        </div>
      </CardHeader>
      <CardContent className="grid gap-2">
        <div
          role={choosing ? "radiogroup" : undefined}
          aria-label={
            choosing ? t("Réseau Thread des nouveaux appareils") : undefined
          }
          className="grid gap-2 sm:grid-cols-2"
        >
          {routes.map((r, i) => (
            <Choice
              key={r.prefix}
              checked={!!r.border_router?.matter && !other}
              onPick={
                choosing && r.border_router ? pick(r.border_router) : undefined
              }
              disabled={choose.isPending}
            >
              <span className="flex flex-wrap items-center justify-between gap-2">
                <span className="flex flex-wrap items-center gap-2">
                  <b className="text-sm">
                    {r.border_router
                      ? r.border_router.name
                      : routes.length > 1
                        ? t("Réseau Thread {n}", { n: i + 1 })
                        : t("Réseau Thread")}
                  </b>
                  {r.border_router?.own && (
                    <span className="rounded-full border px-2 py-0.5 text-xs text-muted-foreground">
                      {t("Votre adaptateur")}
                    </span>
                  )}
                  {r.border_router?.matter && !other && (
                    <span className="rounded-full bg-primary/15 px-2 py-0.5 text-xs text-primary">
                      {t("Utilisé par Matter")}
                    </span>
                  )}
                </span>
                <span className="text-xs text-muted-foreground">
                  {left(r.expires_in)}
                </span>
              </span>
              {r.border_router?.network && (
                <span className="text-sm">
                  {r.border_router.routers > 1
                    ? t("Réseau « {name} » · {n} routeurs de bordure", {
                        name: r.border_router.network,
                        n: r.border_router.routers,
                      })
                    : t("Réseau « {name} »", { name: r.border_router.network })}
                </span>
              )}
              <span className="font-mono text-sm break-all">{r.prefix}</span>
              <span className="text-xs text-muted-foreground">
                {t("Par le routeur de bordure {router} · interface {name}", {
                  router: r.router,
                  name: r.interface,
                })}
              </span>
              {r.border_router?.matter && !r.border_router.api && (
                <span className="text-xs text-muted-foreground">
                  {t(
                    "Réseau que seul le téléphone connaît : les nouveaux appareils s'ajoutent depuis l'appli Android, avec le réseau Thread du téléphone."
                  )}
                </span>
              )}
            </Choice>
          ))}
          {choosing && (
            <>
              {unrouted.map((n) => (
                <Choice
                  key={n.api ?? n.id}
                  checked={n.matter && !other}
                  onPick={pick(n)}
                  disabled={choose.isPending}
                >
                  <span className="flex flex-wrap items-center gap-2">
                    <b className="text-sm">{n.name}</b>
                    {n.own && (
                      <span className="rounded-full border px-2 py-0.5 text-xs text-muted-foreground">
                        {t("Votre adaptateur")}
                      </span>
                    )}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {describe(n)} · {t("pas de route en ce moment")}
                  </span>
                </Choice>
              ))}
              {chosenId && !known.some((n) => n.id === chosenId) && (
                <Choice checked={!other} disabled>
                  <b className="text-sm">
                    {t("Réseau {id}", { id: chosenId })}
                  </b>
                  <span className="text-xs text-muted-foreground">
                    {t("pas entendu en ce moment")}
                  </span>
                </Choice>
              )}
              <Choice
                checked={none}
                onPick={() => {
                  setTyping(null)
                  choose.mutate(null)
                }}
                disabled={choose.isPending}
              >
                <b className="text-sm">{t("Aucun")}</b>
                <span className="text-xs text-muted-foreground">
                  {t("Le réseau Thread du téléphone qui ajoute l'appareil")}
                </span>
              </Choice>
              <Choice
                checked={other}
                onPick={() => setTyping(chosenApi)}
                disabled={choose.isPending}
              >
                <b className="text-sm">{t("Autre routeur de bordure…")}</b>
                <span className="text-xs text-muted-foreground">
                  {other && chosenApi && typing === null
                    ? chosenApi
                    : t("Son adresse et le port de son API OpenThread")}
                </span>
              </Choice>
            </>
          )}
        </div>
        {choosing && typing !== null && (
          <form
            className="grid gap-2"
            onSubmit={(e) => {
              e.preventDefault()
              choose.mutate(
                { border_router: typing.trim() },
                { onSuccess: () => setTyping(null) }
              )
            }}
          >
            <div className="flex flex-wrap gap-2">
              <Input
                className="min-w-60 flex-1 font-mono"
                value={typing}
                autoFocus
                placeholder="192.168.1.70:8081"
                aria-label={t("Adresse du routeur de bordure")}
                onChange={(e) => setTyping(e.target.value)}
              />
              <Button
                type="submit"
                disabled={!typing.trim() || choose.isPending}
              >
                {t("Utiliser pour Matter")}
              </Button>
              <Button
                type="button"
                variant="ghost"
                onClick={() => setTyping(null)}
              >
                {t("Annuler")}
              </Button>
            </div>
            <p className="text-xs text-muted-foreground">
              {t(
                "L'API OpenThread (REST) du routeur de bordure, souvent sur le port 8081."
              )}
            </p>
          </form>
        )}
        {routes.length > 1 && (
          <p className="text-sm text-muted-foreground">
            {t(
              "Plusieurs réseaux Thread distincts : Breezone pilote les appareils de chacun, mais ceux d'un réseau ne relaient pas ceux d'un autre. Les nouveaux appareils rejoignent celui utilisé par Matter."
            )}
          </p>
        )}
        {state === "none" && (
          <p className="text-sm text-muted-foreground">
            {t(
              "Aucun routeur de bordure Thread ne s'est annoncé sur le réseau local. Vérifiez qu'une enceinte, un boîtier TV ou un coordinateur faisant routeur de bordure est allumé sur le même réseau que Breezone, et que l'IPv6 est activé sur la box."
            )}
          </p>
        )}
        {state === "off" && (
          <p className="text-sm text-muted-foreground">
            {t(
              "Le service Thread n'est pas lancé. Sur certains serveurs, les appareils Thread restent injoignables sans lui : il pose les routes que les routeurs de bordure annoncent. Il démarre avec le profil Matter du fichier docker-compose."
            )}
          </p>
        )}
        {state !== "ok" && (
          <div className="flex flex-wrap gap-2">
            {state === "off" && (
              <Button asChild>
                <a href={GUIDE} target="_blank" rel="noreferrer">
                  <ExternalLink /> {t("Ouvrir le guide")}
                </a>
              </Button>
            )}
            <Button
              variant="outline"
              disabled={thread.isFetching}
              onClick={() => thread.refetch()}
            >
              <RefreshCw className={thread.isFetching ? "animate-spin" : ""} />
              {t("Réessayer")}
            </Button>
          </div>
        )}
      </CardContent>
    </Card>
  )
}
