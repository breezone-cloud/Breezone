import { useEffect, useRef, useState, type ReactNode } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Loader2 } from "lucide-react"
import { toast } from "sonner"
import { api, type DeviceView, type SourceView } from "@/lib/api"
import { RoomSelect } from "@/components/room-select"
import { errorText } from "@/lib/format"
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
import { Input } from "@/components/ui/input"

/** Who makes a radio chip, from its name. */
function chipMaker(chip?: string) {
  if (!chip) return null
  const c = chip.toUpperCase()
  if (c.startsWith("CC")) return "Texas Instruments"
  if (c.startsWith("EFR32") || c.startsWith("MGM")) return "Silicon Labs"
  return null
}

/**
 * Asks the radio container to turn Zigbee on with a coordinator, then adds the Zigbee2MQTT module
 * as soon as it answers (it may take a minute).
 */
function useZigbeeStart(onDone: (s: SourceView) => void) {
  const qc = useQueryClient()
  const setup = useQuery({
    queryKey: ["zigbee-setup"],
    queryFn: api.zigbeeSetup,
    refetchOnWindowFocus: false,
  })
  const start = useMutation({
    mutationFn: ({ address, adapter }: { address: string; adapter?: string }) =>
      api.startZigbee(address, adapter),
    onSuccess: (s) => qc.setQueryData(["zigbee-setup"], s),
    onError: (e) => toast.error(errorText(e)),
  })
  const token = setup.data?.token
  const host = setup.data?.host
  const add = useMutation({
    mutationFn: () =>
      api.createSource({
        driver: "zigbee2mqtt",
        name: "Zigbee",
        config: { host: host!, token: token! },
      }),
    onSuccess: (s) => {
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["zigbee-setup"] })
      onDone(s)
    },
  })
  const sources = useQuery({ queryKey: ["sources"], queryFn: api.sources })
  // The module may already be there: added by an earlier visit, or by hand.
  const added =
    !sources.data ||
    sources.data.some(
      (s) => s.driver === "zigbee2mqtt" && s.config.host === host
    )
  const adding = useRef(add.mutate)
  useEffect(() => {
    adding.current = add.mutate
  })
  const [tries, setTries] = useState(0)
  useEffect(() => {
    if (!token || !host || added || tries >= 30) return
    if (add.isPending || add.isSuccess) return
    const timer = setTimeout(() => {
      adding.current()
      setTries((n) => n + 1)
    }, 4000)
    return () => clearTimeout(timer)
  }, [token, host, added, tries, add.isPending, add.isSuccess])
  return {
    setup,
    start,
    /** Still waiting for Zigbee2MQTT to answer. */
    waiting: tries < 30,
    retry: () => setTries(0),
    addError: add.error,
    added,
  }
}

/** Turns Zigbee on in its container: pick the coordinator, wait for it to start, add the module. */
export function ZigbeeSetupCard({
  onDone,
}: {
  onDone: (s: SourceView) => void
}) {
  const { setup, start, waiting, retry, addError, added } =
    useZigbeeStart(onDone)
  const [picked, setPicked] = useState<string>()
  const [typed, setTyped] = useState("")

  const data = setup.data
  // No container, or one set up by hand: the module is added by its address, below.
  if (!data?.available || (data.configured && !data.token) || added) return null
  const first =
    data.coordinators.find((c) => c.recommended) ?? data.coordinators[0]
  const coordinator =
    picked === "" || data.coordinators.length === 0
      ? typed.trim()
      : (picked ?? first.address)
  const adapter = data.coordinators.find(
    (c) => c.address === coordinator
  )?.adapter

  return (
    <div className="grid gap-3 rounded-2xl border border-primary/40 bg-primary/5 p-3">
      <div className="text-sm font-medium">{t("Activer le Zigbee")}</div>
      {data.token ? (
        <div className="grid gap-2 text-sm text-muted-foreground">
          {waiting ? (
            <p className="flex items-center gap-2">
              <Loader2 className="size-4 animate-spin" />
              {t("Démarrage du Zigbee… cela peut prendre une minute.")}
            </p>
          ) : (
            <>
              <p>
                {t(
                  "Le coordinateur ne répond pas. Vérifiez son adresse et qu'aucun autre logiciel ne l'utilise."
                )}
                {addError && (
                  <span className="block">{errorText(addError)}</span>
                )}
              </p>
              <Button variant="outline" onClick={retry}>
                {t("Réessayer")}
              </Button>
            </>
          )}
        </div>
      ) : (
        <form
          className="grid gap-2"
          onSubmit={(e) => {
            e.preventDefault()
            start.mutate({ address: coordinator, adapter })
          }}
        >
          <p className="text-sm text-muted-foreground">
            {t("Coordinateur (la radio Zigbee)")}
          </p>
          {data.coordinators.map((c) => (
            <button
              type="button"
              key={c.address}
              aria-pressed={coordinator === c.address}
              onClick={() => setPicked(c.address)}
              className={cn(
                "rounded-2xl border p-3 text-left",
                coordinator === c.address && "border-primary bg-primary/10"
              )}
            >
              <span className="flex flex-wrap items-center gap-2">
                <b className="text-sm">{c.name}</b>
                {c.recommended && data.coordinators.length > 1 && (
                  <span className="rounded-full bg-primary/15 px-2 py-0.5 text-xs text-primary">
                    {t("Conseillée")}
                  </span>
                )}
              </span>
              <span className="block text-xs text-muted-foreground">
                {[chipMaker(c.chip), c.address].filter(Boolean).join(" · ")}
              </span>
            </button>
          ))}
          <Input
            value={typed}
            aria-label={t("Adresse du coordinateur")}
            placeholder={t("Adresse du coordinateur")}
            onFocus={() => setPicked("")}
            onChange={(e) => setTyped(e.target.value)}
          />
          <Button type="submit" disabled={!coordinator || start.isPending}>
            {t("Activer le Zigbee")}
          </Button>
        </form>
      )}
    </div>
  )
}

/** The coordinator moved (new address or port): the container takes the new one and keeps its network. */
export function ZigbeeCoordinatorCard({ host }: { host: string }) {
  const qc = useQueryClient()
  const setup = useQuery({
    queryKey: ["zigbee-setup"],
    queryFn: api.zigbeeSetup,
    refetchOnWindowFocus: false,
    refetchInterval: (q) => (q.state.data?.moving ? 3000 : false),
  })
  const [typed, setTyped] = useState<string>()
  const move = useMutation({
    mutationFn: (to: string) => api.moveZigbeeCoordinator(to),
    onSuccess: (s) => {
      qc.setQueryData(["zigbee-setup"], s)
      setTyped(undefined)
      toast.success(t("Le Zigbee redémarre avec la nouvelle adresse."))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const data = setup.data
  // Only the module of this radio container, with a coordinator on the network.
  if (!data?.configured || !data.coordinator || data.host !== host) return null
  const value = typed ?? data.coordinator
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Coordinateur Zigbee")}</CardTitle>
        <CardDescription>
          {t(
            "Si le coordinateur a changé d'adresse, donnez la nouvelle : le réseau Zigbee et ses appareils sont gardés."
          )}
        </CardDescription>
      </CardHeader>
      <CardContent>
        <form
          className="flex flex-wrap gap-2"
          onSubmit={(e) => {
            e.preventDefault()
            move.mutate(value.trim())
          }}
        >
          <Input
            className="min-w-40 flex-1 font-mono"
            value={value}
            aria-label={t("Adresse du coordinateur")}
            onChange={(e) => setTyped(e.target.value)}
          />
          <Button
            type="submit"
            variant="outline"
            disabled={
              data.moving ||
              move.isPending ||
              !value.trim() ||
              value.trim() === data.coordinator
            }
          >
            {(data.moving || move.isPending) && (
              <Loader2 className="animate-spin" />
            )}
            {t("Changer l'adresse")}
          </Button>
        </form>
      </CardContent>
    </Card>
  )
}

/** A device that joined during the last search, as the Zigbee2MQTT module tells it. */
type Joining = {
  id: string
  name: string
  model: string | null
  status: "joined" | "interviewing" | "ready" | "unsupported" | "failed"
}

const SEARCH_S = 60

function joiningLabel(status: Joining["status"]) {
  switch (status) {
    case "joined":
      return t("Arrivé, en cours de présentation…")
    case "interviewing":
      return t("En cours de configuration…")
    case "ready":
      return t("Ajouté")
    case "unsupported":
      return t("Pas encore pris en charge")
    case "failed":
      return t("La configuration a échoué : rapprochez-le et recommencez")
  }
}

/** Opens the Zigbee network for a minute and shows each device as it joins, to put it in a room. */
export function ZigbeePairCard({ bridge }: { bridge: DeviceView }) {
  const qc = useQueryClient()
  const pairing = bridge.state?.pairing === true
  const joining = Array.isArray(bridge.state?.joining)
    ? (bridge.state.joining as Joining[])
    : []
  const busy = joining.some(
    (j) => j.status === "joined" || j.status === "interviewing"
  )
  // While the network is open or a device gets ready, what the module says is read often.
  const devices = useQuery({
    queryKey: ["devices"],
    queryFn: api.devices,
    refetchInterval: pairing || busy ? 2000 : false,
  })
  const [startedAt, setStartedAt] = useState<number>()
  const [now, setNow] = useState(() => Date.now())
  useEffect(() => {
    if (!pairing) return
    const timer = setInterval(() => setNow(Date.now()), 1000)
    return () => clearInterval(timer)
  }, [pairing])
  const pair = useMutation({
    mutationFn: (on: boolean) =>
      api.act(bridge.id, "zigbee.bridge", "pair", { on }),
    onSuccess: (_, on) => {
      setStartedAt(on ? Date.now() : undefined)
      setNow(Date.now())
      qc.invalidateQueries({ queryKey: ["devices"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const left =
    pairing && startedAt
      ? Math.max(0, SEARCH_S - Math.floor((now - startedAt) / 1000))
      : null
  const all = devices.data ?? []
  // The Breezone devices a Zigbee device became (`0x…`, `0x…/sensors`).
  const madeOf = (j: Joining) =>
    all.filter(
      (d) =>
        d.source_id === bridge.source_id &&
        typeof d.reference === "string" &&
        (d.reference === j.id || d.reference.startsWith(`${j.id}/`))
    )

  return (
    <Card className="rounded-3xl">
      <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-3">
        <div className="grid gap-1.5">
          <CardTitle>{t("Ajouter des appareils Zigbee")}</CardTitle>
          <CardDescription>
            {pairing
              ? t(
                  "Mettez l'appareil en mode appairage (souvent un appui long, ou l'allumer et l'éteindre cinq fois)."
                )
              : t(
                  "Le réseau Zigbee s'ouvre une minute : les appareils mis en mode appairage le rejoignent et apparaissent ici."
                )}
          </CardDescription>
        </div>
        {pairing ? (
          <Button
            variant="outline"
            disabled={pair.isPending}
            onClick={() => pair.mutate(false)}
          >
            {t("Arrêter")}
          </Button>
        ) : (
          <Button disabled={pair.isPending} onClick={() => pair.mutate(true)}>
            {pair.isPending && <Loader2 className="animate-spin" />}
            {t("Ajouter des appareils")}
          </Button>
        )}
      </CardHeader>
      {(pairing || joining.length > 0) && (
        <CardContent className="grid gap-2">
          {pairing && (
            <p className="flex items-center gap-2 text-sm text-muted-foreground">
              <Loader2 className="size-4 animate-spin" />
              {left !== null
                ? t("Recherche en cours · {s} s", { s: left })
                : t("Recherche en cours")}
            </p>
          )}
          {joining.length === 0 && pairing && (
            <p className="text-sm text-muted-foreground">
              {t("Aucun appareil pour l'instant.")}
            </p>
          )}
          {joining.map((j) => {
            const made = j.status === "ready" ? madeOf(j) : []
            return (
              <div key={j.id} className="grid gap-2 rounded-2xl border p-3">
                <div className="flex flex-wrap items-center gap-2">
                  <div className="min-w-0 flex-1">
                    <div className="font-medium">{j.model ?? j.name}</div>
                    <div
                      className={cn(
                        "flex items-center gap-1.5 text-xs text-muted-foreground",
                        j.status === "failed" && "text-destructive"
                      )}
                    >
                      {(j.status === "joined" ||
                        j.status === "interviewing") && (
                        <Loader2 className="size-3 animate-spin" />
                      )}
                      {joiningLabel(j.status)}
                    </div>
                  </div>
                </div>
                {made.map((d) => (
                  <div key={d.id} className="flex flex-wrap items-center gap-2">
                    <span className="min-w-0 flex-1 truncate text-sm">
                      {d.name}
                    </span>
                    <RoomSelect
                      deviceId={d.id}
                      roomId={d.room_id}
                      className="w-48"
                    />
                  </div>
                ))}
              </div>
            )
          })}
        </CardContent>
      )}
    </Card>
  )
}

/** `host` of `host:port`. */
const hostOf = (address: string) => address.replace(/:\d+$/, "")

/**
 * Zigbee on the page of a radio adapter: each of its radios set as a coordinator, to use for
 * Zigbee in one click (the request to the radio container, then the Zigbee2MQTT module added).
 */
export function AdapterZigbeeCard({
  host,
  adapter,
}: {
  /** Address of the adapter. */
  host: string
  /** Its device (`radio.adapter`): the names of its radios. */
  adapter?: DeviceView
}) {
  const sources = useQuery({ queryKey: ["sources"], queryFn: api.sources })
  const { setup, start, waiting, retry, addError } = useZigbeeStart((s) =>
    toast.success(t("« {name} » ajouté", { name: s.name }))
  )
  const data = setup.data
  // The search for its radios takes a few seconds (the network, then the adapter itself).
  if (!data || !sources.data)
    return (
      <Card className="rounded-3xl">
        <CardHeader>
          <CardTitle>{t("Zigbee")}</CardTitle>
        </CardHeader>
        <CardContent>
          <p className="flex items-center gap-2 text-sm text-muted-foreground">
            <Loader2 className="size-4 animate-spin" />
            {t("Recherche des radios de l'adaptateur…")}
          </p>
        </CardContent>
      </Card>
    )
  const zigbee = sources.data.find((s) => s.driver === "zigbee2mqtt")
  const radioAt = (address: string) => {
    const port = Number(address.split(":").pop())
    const n = Math.round((port - 6638) / 1000) + 1
    const chip = adapter?.state?.[`radio${n}`]
    return typeof chip === "string" ? chip : null
  }

  let body: ReactNode
  if (!data.available) {
    body = (
      <p className="text-sm text-muted-foreground">
        {t(
          "Le conteneur radio de Breezone n'est pas lancé : sans lui, cet adaptateur ne peut pas servir au Zigbee. Lancez son service zigbee, comme le décrit la documentation d'installation."
        )}
      </p>
    )
  } else if (data.coordinator && hostOf(data.coordinator) === host) {
    const chip = radioAt(data.coordinator)
    body = (
      <p className="text-sm text-muted-foreground">
        {chip
          ? t("Le Zigbee de Breezone utilise sa radio {chip} ({address}).", {
              chip,
              address: data.coordinator,
            })
          : t("Le Zigbee de Breezone utilise cet adaptateur ({address}).", {
              address: data.coordinator,
            })}
      </p>
    )
  } else if (data.token && !zigbee) {
    body = waiting ? (
      <p className="flex items-center gap-2 text-sm text-muted-foreground">
        <Loader2 className="size-4 animate-spin" />
        {t("Démarrage du Zigbee… cela peut prendre une minute.")}
      </p>
    ) : (
      <div className="grid gap-2 text-sm text-muted-foreground">
        <p>
          {t(
            "Le coordinateur ne répond pas. Vérifiez son adresse et qu'aucun autre logiciel ne l'utilise."
          )}
          {addError && <span className="block">{errorText(addError)}</span>}
        </p>
        <Button
          variant="outline"
          className="justify-self-start"
          onClick={retry}
        >
          {t("Réessayer")}
        </Button>
      </div>
    )
  } else if (data.configured) {
    body = (
      <p className="text-sm text-muted-foreground">
        {data.coordinator
          ? t(
              "Le Zigbee de Breezone utilise déjà un autre coordinateur ({address}).",
              { address: data.coordinator }
            )
          : t("Le Zigbee de Breezone utilise déjà un autre coordinateur.")}
      </p>
    )
  } else {
    const mine = data.coordinators.filter((c) => hostOf(c.address) === host)
    body =
      mine.length === 0 ? (
        <p className="text-sm text-muted-foreground">
          {t(
            "Aucune de ses radios n'est réglée en coordinateur Zigbee : changez son mode dans l'interface web de l'adaptateur."
          )}
        </p>
      ) : (
        <div className="grid gap-2">
          {mine.map((c) => (
            <div
              key={c.address}
              className={cn(
                "flex flex-wrap items-center gap-3 rounded-2xl border p-3",
                c.recommended && mine.length > 1 && "border-primary/40"
              )}
            >
              <div className="min-w-0 flex-1">
                <span className="flex flex-wrap items-center gap-2">
                  <b className="text-sm">{c.chip ?? c.name}</b>
                  {c.recommended && mine.length > 1 && (
                    <span className="rounded-full bg-primary/15 px-2 py-0.5 text-xs text-primary">
                      {t("Conseillée")}
                    </span>
                  )}
                </span>
                <span className="block text-xs text-muted-foreground">
                  {[chipMaker(c.chip), t("Coordinateur Zigbee"), c.address]
                    .filter(Boolean)
                    .join(" · ")}
                </span>
              </div>
              <Button
                variant={c.recommended ? "default" : "outline"}
                disabled={start.isPending}
                onClick={() =>
                  start.mutate({ address: c.address, adapter: c.adapter })
                }
              >
                {start.isPending && start.variables?.address === c.address && (
                  <Loader2 className="animate-spin" />
                )}
                {t("Utiliser pour le Zigbee")}
              </Button>
            </div>
          ))}
          <p className="text-xs text-muted-foreground">
            {t(
              "Breezone démarre le Zigbee sur cette radio et ajoute le module Zigbee : un nouveau réseau Zigbee est créé, sa clé reste dans le conteneur radio."
            )}
          </p>
        </div>
      )
  }

  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Zigbee")}</CardTitle>
      </CardHeader>
      <CardContent>{body}</CardContent>
    </Card>
  )
}
