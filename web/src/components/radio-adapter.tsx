import type { ReactNode } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { ExternalLink, Loader2, RotateCcw } from "lucide-react"
import { toast } from "sonner"
import { api, type DeviceView } from "@/lib/api"
import { errorText, formatTemp } from "@/lib/format"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card"
import { Switch } from "@/components/ui/switch"
import { useMatterThreadChoice } from "@/components/thread-choice"
import {
  adapterOfChip,
  chipMaker,
  hostOf,
  useZigbeeStart,
} from "@/components/zigbee-setup"

const text = (v: unknown) => (typeof v === "string" && v ? v : undefined)
const num = (v: unknown) => (typeof v === "number" ? v : undefined)

function useAct(adapter: DeviceView) {
  const qc = useQueryClient()
  return useMutation({
    mutationFn: ({
      action,
      params,
    }: {
      action: string
      params: Record<string, unknown>
    }) => api.act(adapter.id, "radio.adapter", action, params),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["devices"] }),
    onError: (e) => toast.error(errorText(e)),
  })
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-center gap-3 border-t py-2.5 first:border-t-0">
      <span className="min-w-0 flex-1 text-sm">{label}</span>
      {children}
    </div>
  )
}

/** What the adapter is beside its radios: its processor, its lights, its restart. */
export function AdapterCard({ adapter }: { adapter: DeviceView }) {
  const s = adapter.state ?? {}
  const act = useAct(adapter)
  const cpu = num(s.cpu_temperature)
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Adaptateur")}</CardTitle>
      </CardHeader>
      <CardContent className="grid">
        {cpu !== undefined && (
          <Row label={t("Température du processeur")}>
            <span className="text-sm text-muted-foreground tabular-nums">
              {formatTemp(cpu)}
            </span>
          </Row>
        )}
        {typeof s.leds === "boolean" && (
          <Row label={t("Voyants")}>
            <Switch
              checked={s.leds}
              disabled={act.isPending}
              onCheckedChange={(on) =>
                act.mutate({ action: "set_leds", params: { on } })
              }
            />
          </Row>
        )}
        {typeof s.night_mode === "boolean" && (
          <Row label={t("Éteindre les voyants la nuit")}>
            <Switch
              checked={s.night_mode}
              disabled={act.isPending}
              onCheckedChange={(on) =>
                act.mutate({ action: "set_night_mode", params: { on } })
              }
            />
          </Row>
        )}
        <Row label={t("Redémarrer l'adaptateur")}>
          <Button
            variant="outline"
            size="sm"
            disabled={act.isPending}
            onClick={() => act.mutate({ action: "restart", params: {} })}
          >
            <RotateCcw />
            {t("Redémarrer")}
          </Button>
        </Row>
      </CardContent>
    </Card>
  )
}

function roleLabel(role?: string) {
  switch (role) {
    case "zigbee_coordinator":
      return t("Coordinateur Zigbee")
    case "zigbee_router":
      return t("Routeur Zigbee")
    case "zigbee_hub":
      return t("Hub Zigbee")
    case "thread":
      return t("Thread")
    case "zwave":
      return t("Z-Wave")
    default:
      return t("Mode inconnu")
  }
}

function threadStateLabel(state?: string) {
  switch (state) {
    case "leader":
      return t("Chef du réseau")
    case "router":
      return t("Routeur")
    case "child":
      return t("Enfant")
    case "detached":
      return t("Détaché")
    default:
      return t("Arrêté")
  }
}

function Badge({ on, children }: { on?: boolean; children: ReactNode }) {
  return (
    <span
      className={cn(
        "rounded-full px-2 py-0.5 text-xs whitespace-nowrap",
        on ? "bg-primary/15 text-primary" : "bg-muted text-muted-foreground"
      )}
    >
      {children}
    </span>
  )
}

function Facts({ items }: { items: [string, ReactNode][] }) {
  return (
    <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
      {items.map(([k, v]) => (
        <div key={k} className="contents">
          <dt className="text-muted-foreground">{k}</dt>
          <dd>{v}</dd>
        </div>
      ))}
    </dl>
  )
}

/**
 * The radios of the adapter, each with the mode set in the adapter and what Breezone does with
 * it: the Zigbee network on a coordinator, Matter on the Thread network of its border router.
 */
export function RadiosCard({
  host,
  adapter,
  zigbeeDevices,
  threadDevices,
}: {
  /** Address of the adapter. */
  host: string
  adapter: DeviceView
  /** The devices of each Zigbee network of the adapter, by network. */
  zigbeeDevices: Record<number, number>
  threadDevices: number
}) {
  const s = adapter.state ?? {}
  const act = useAct(adapter)
  const sources = useQuery({ queryKey: ["sources"], queryFn: api.sources })
  const { setup, start, pending, waiting } = useZigbeeStart((x) =>
    toast.success(t("« {name} » ajouté", { name: x.name }))
  )
  const matter = sources.data?.find((x) => x.driver === "matter")
  const threadRadio = text(s.thread_radio)
  const threadAddress = text(s.thread_address)
  // Its border router for Matter, or none: the network of the phone.
  const { choose: forMatter } = useMatterThreadChoice()
  const matterUses =
    !!threadAddress && matter?.config.thread_border_router === threadAddress
  const data = setup.data
  const radios = [1, 2]
    .map((n) => ({
      n,
      chip: text(s[`radio${n}`]),
      role: text(s[`radio${n}_role`]),
      temperature: num(s[`radio${n}_temperature`]),
    }))
    .filter((r) => r.chip)
  const ui = `http://${host}`

  const restart = (chip: string) => (
    <Button
      variant="outline"
      size="sm"
      disabled={act.isPending}
      onClick={() =>
        act.mutate({ action: "restart_radio", params: { radio: chip } })
      }
    >
      {t("Redémarrer la radio")}
    </Button>
  )
  const modePage = (
    <Button variant="outline" size="sm" asChild>
      <a href={ui} target="_blank" rel="noreferrer">
        {t("Ouvrir l'interface de l'adaptateur")}
        <ExternalLink />
      </a>
    </Button>
  )

  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Radios")}</CardTitle>
        <CardDescription>
          {t(
            "Le mode de chaque radio se règle dans l'interface de l'adaptateur."
          )}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-3">
        {radios.map(({ n, chip, role, temperature }) => {
          const name = chip!
          // As Breezone would find it: the stack its chip needs, Texas Instruments first.
          const stack = adapterOfChip(name)
          const recommended = stack === "zstack"
          // Radio N of an SMLIGHT adapter listens on port 6638 + 1000 × (N − 1).
          const port = String(6638 + 1000 * (n - 1))
          const network = data?.networks.find(
            (x) =>
              !!x.coordinator &&
              hostOf(x.coordinator) === host &&
              (x.coordinator.match(/:(\d+)$/)?.[1] ?? "6638") === port
          )
          const zigbeeHere =
            role === "zigbee_coordinator" &&
            !!network?.configured &&
            network.id !== pending?.id
          const borderRouter = role === "thread" && threadRadio === name
          let status: ReactNode
          let badge: ReactNode = null
          let body: ReactNode = null
          let actions: ReactNode = restart(name)
          if (borderRouter) {
            status = t("Thread · routeur de bordure de l'adaptateur (bêta)")
            badge = matterUses ? (
              <Badge on>{t("Réseau de Breezone")}</Badge>
            ) : (
              <Badge>{t("Pas utilisé")}</Badge>
            )
            const network = text(s.thread_network)
            const channel = num(s.thread_channel)
            const routers = num(s.thread_routers)
            body = (
              <Facts
                items={[
                  [
                    t("Réseau"),
                    network
                      ? channel !== undefined
                        ? t("{network} · canal {channel}", {
                            network,
                            channel,
                          })
                        : network
                      : "—",
                  ],
                  [
                    t("Rôle"),
                    routers !== undefined && s.thread_state !== "disabled"
                      ? t("{state} · {n} routeur(s)", {
                          state: threadStateLabel(text(s.thread_state)),
                          n: routers,
                        })
                      : threadStateLabel(text(s.thread_state)),
                  ],
                  ...(matterUses
                    ? ([[t("Appareils"), threadDevices]] as [
                        string,
                        ReactNode,
                      ][])
                    : []),
                ]}
              />
            )
            actions = (
              <>
                {matterUses ? (
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={forMatter.isPending}
                    onClick={() => forMatter.mutate(null)}
                  >
                    {t("Ne plus l'utiliser pour Matter")}
                  </Button>
                ) : (
                  <Button
                    size="sm"
                    disabled={forMatter.isPending || !matter}
                    onClick={() =>
                      forMatter.mutate({ border_router: threadAddress })
                    }
                  >
                    {forMatter.isPending && (
                      <Loader2 className="animate-spin" />
                    )}
                    {t("Utiliser pour Matter")}
                  </Button>
                )}
                {restart(name)}
              </>
            )
            if (!matter)
              body = (
                <>
                  {body}
                  <p className="text-xs text-muted-foreground">
                    {t(
                      "Ajoutez d'abord le module Matter (Ajouter un module) : ses nouveaux appareils en Thread rejoindront ce réseau."
                    )}
                  </p>
                </>
              )
            else if (!matterUses)
              body = (
                <>
                  {body}
                  <p className="text-xs text-muted-foreground">
                    {t(
                      "Les nouveaux appareils Matter en Thread rejoindront ce réseau. Ceux ajoutés depuis l'appli d'une marque (Google Home, Apple Maison…) vont sur le réseau de cette marque."
                    )}
                  </p>
                </>
              )
          } else if (zigbeeHere) {
            status = t("Coordinateur Zigbee · Zigbee de Breezone")
            badge = <Badge on>{t("En marche")}</Badge>
            body = zigbeeDevices[network!.id] !== undefined && (
              <Facts items={[[t("Appareils"), zigbeeDevices[network!.id]]]} />
            )
          } else if (role === "zigbee_coordinator") {
            if (network) {
              status = t("Coordinateur Zigbee")
              body = waiting ? (
                <p className="flex items-center gap-2 text-sm text-muted-foreground">
                  <Loader2 className="size-4 animate-spin" />
                  {t("Démarrage du Zigbee… cela peut prendre une minute.")}
                </p>
              ) : (
                <p className="text-xs text-muted-foreground">
                  {t(
                    "Le coordinateur ne répond pas. Vérifiez son adresse et qu'aucun autre logiciel ne l'utilise."
                  )}
                </p>
              )
            } else if (data && !data.available) {
              status = t("Coordinateur Zigbee · libre")
              badge = <Badge>{t("Libre")}</Badge>
              body = (
                <p className="text-xs text-muted-foreground">
                  {t(
                    "Le conteneur radio de Breezone n'est pas lancé : sans lui, cette radio ne peut pas servir au Zigbee."
                  )}
                </p>
              )
            } else if (data?.more) {
              status = t("Coordinateur Zigbee · libre")
              badge = recommended ? (
                <Badge on>{t("Conseillée")}</Badge>
              ) : (
                <Badge>{t("Libre")}</Badge>
              )
              actions = (
                <>
                  <Button
                    size="sm"
                    variant={recommended ? "default" : "outline"}
                    disabled={start.isPending}
                    onClick={() =>
                      start.mutate({
                        address: `${host}:${port}`,
                        adapter: stack,
                        name: `${adapter.name} · ${name}`,
                      })
                    }
                  >
                    {start.isPending && <Loader2 className="animate-spin" />}
                    {t("Utiliser pour le Zigbee")}
                  </Button>
                  {restart(name)}
                </>
              )
            } else {
              status = t("Coordinateur Zigbee · libre")
              badge = <Badge>{t("Libre")}</Badge>
              if (!threadRadio)
                body = (
                  <>
                    <p className="text-xs text-muted-foreground">
                      {t(
                        "Pour un réseau Thread, choisissez « Thread+OTBR running on device » pour cette radio dans la page Mode de l'adaptateur."
                      )}
                    </p>
                    <p className="rounded-xl border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs text-amber-200">
                      {t(
                        "Ce mode est en bêta chez SMLIGHT : il active l'IPv6 de l'adaptateur et coupe son pont Ethernet-Wi-Fi et son hub Zigbee interne."
                      )}
                    </p>
                  </>
                )
              actions = (
                <>
                  {!threadRadio && modePage}
                  {restart(name)}
                </>
              )
            }
          } else {
            status = roleLabel(role)
            body = (
              <p className="text-xs text-muted-foreground">
                {t(
                  "Breezone ne se sert pas de ce mode : il se change dans la page Mode de l'adaptateur."
                )}
              </p>
            )
            actions = (
              <>
                {modePage}
                {restart(name)}
              </>
            )
          }
          const used = borderRouter ? matterUses : zigbeeHere
          return (
            <div
              key={n}
              className={cn(
                "grid gap-3 rounded-2xl border p-3",
                used && "border-primary/40 bg-primary/5"
              )}
            >
              <div className="flex flex-wrap items-start gap-2">
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap items-baseline gap-x-2">
                    <b className="text-sm">
                      {t("Radio {n} · {chip}", { n, chip: name })}
                    </b>
                    <span className="text-xs text-muted-foreground">
                      {[
                        chipMaker(name),
                        temperature !== undefined && formatTemp(temperature),
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </span>
                  </div>
                  <div className="text-xs text-muted-foreground">{status}</div>
                </div>
                {badge}
              </div>
              {body}
              <div className="flex flex-wrap gap-2">{actions}</div>
            </div>
          )
        })}
      </CardContent>
    </Card>
  )
}
