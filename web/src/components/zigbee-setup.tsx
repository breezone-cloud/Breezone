import { useEffect, useRef, useState, type ReactNode } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Loader2 } from "lucide-react"
import { toast } from "sonner"
import {
  api,
  type DeviceView,
  type SourceView,
  type ZigbeeNetwork,
} from "@/lib/api"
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
export function chipMaker(chip?: string) {
  if (!chip) return null
  const c = chip.toUpperCase()
  if (c.startsWith("CC")) return "Texas Instruments"
  if (c.startsWith("EFR32") || c.startsWith("MGM")) return "Silicon Labs"
  return null
}

/** The Zigbee2MQTT adapter of a radio chip: Texas Instruments speak Z-Stack, Silicon Labs EmberZNet. */
export function adapterOfChip(chip?: string) {
  const c = chip?.toUpperCase() ?? ""
  if (c.startsWith("CC")) return "zstack"
  if (c.startsWith("EFR32") || c.startsWith("MGM")) return "ember"
  return undefined
}

/**
 * Asks the radio container to start a Zigbee network on a coordinator, then adds its Zigbee2MQTT
 * module as soon as it answers (it may take a minute). Each network has a module of its own.
 */
export function useZigbeeStart(onDone: (s: SourceView) => void) {
  const qc = useQueryClient()
  const setup = useQuery({
    queryKey: ["zigbee-setup"],
    queryFn: api.zigbeeSetup,
    refetchOnWindowFocus: false,
  })
  const sources = useQuery({ queryKey: ["sources"], queryFn: api.sources })
  const [tries, setTries] = useState(0)
  const add = useMutation({
    mutationFn: (n: ZigbeeNetwork) =>
      api.createSource({
        driver: "zigbee2mqtt",
        name: n.name ? t("Zigbee · {name}", { name: n.name }) : "Zigbee",
        config: { host: n.host, token: n.token! },
      }),
    onSuccess: (s) => {
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["zigbee-setup"] })
      setTries(0)
      onDone(s)
    },
  })
  const start = useMutation({
    mutationFn: ({
      address,
      adapter,
      name,
    }: {
      address: string
      adapter?: string
      name?: string
    }) => api.startZigbee(address, adapter, name),
    onSuccess: (s) => {
      qc.setQueryData(["zigbee-setup"], s)
      qc.removeQueries({ queryKey: ["zigbee-coordinators"] })
      add.reset()
      setTries(0)
    },
    onError: (e) => toast.error(errorText(e)),
  })
  // A network Breezone asked for, whose module is not there yet (added by an earlier visit, or by
  // hand, it is).
  const pending = sources.data
    ? setup.data?.networks.find(
        (n) =>
          n.token &&
          !sources.data.some(
            (s) => s.driver === "zigbee2mqtt" && s.config.host === n.host
          )
      )
    : undefined
  const adding = useRef(add.mutate)
  useEffect(() => {
    adding.current = add.mutate
  })
  useEffect(() => {
    if (!pending || tries >= 30) return
    if (add.isPending || add.isSuccess) return
    const timer = setTimeout(() => {
      adding.current(pending)
      setTries((n) => n + 1)
    }, 4000)
    return () => clearTimeout(timer)
  }, [pending, tries, add.isPending, add.isSuccess])
  return {
    setup,
    start,
    /** The network started whose module waits to be added. */
    pending,
    /** Still waiting for Zigbee2MQTT to answer. */
    waiting: tries < 30,
    retry: () => setTries(0),
    addError: add.error,
  }
}

/** Turns Zigbee on in its container: pick the coordinator, wait for it to start, add the module. */
export function ZigbeeSetupCard({
  onDone,
}: {
  onDone: (s: SourceView) => void
}) {
  const { setup, start, pending, waiting, retry, addError } =
    useZigbeeStart(onDone)
  const [picked, setPicked] = useState<string>()
  const [typed, setTyped] = useState("")
  const data = setup.data
  const open = !!data?.available && !pending && data.more
  // The search takes a few seconds: only to start a network.
  const found = useQuery({
    queryKey: ["zigbee-coordinators"],
    queryFn: api.zigbeeCoordinators,
    refetchOnWindowFocus: false,
    enabled: open,
  })

  // No container, or no room for another network: a module is added by its address, below.
  if (!data?.available || (!pending && !data.more)) return null
  const coordinators = found.data?.coordinators ?? []
  const first = coordinators.find((c) => c.recommended) ?? coordinators[0]
  const coordinator =
    picked === "" || coordinators.length === 0
      ? typed.trim()
      : (picked ?? first.address)
  const picking = coordinators.find((c) => c.address === coordinator)
  const another = data.networks.some((n) => n !== pending)

  return (
    <div className="grid gap-3 rounded-2xl border border-primary/40 bg-primary/5 p-3">
      <div className="text-sm font-medium">
        {another ? t("Ajouter un réseau Zigbee") : t("Activer le Zigbee")}
      </div>
      {another && !pending && (
        <p className="text-sm text-muted-foreground">
          {t(
            "Chaque coordinateur porte un réseau Zigbee à lui, avec ses propres appareils."
          )}
        </p>
      )}
      {pending ? (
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
            start.mutate({
              address: coordinator,
              adapter: picking?.adapter,
              name: picking?.name,
            })
          }}
        >
          <p className="text-sm text-muted-foreground">
            {t("Coordinateur (la radio Zigbee)")}
          </p>
          {found.isLoading && (
            <p className="flex items-center gap-2 text-sm text-muted-foreground">
              <Loader2 className="size-4 animate-spin" />
              {t("Recherche en cours")}
            </p>
          )}
          {coordinators.map((c) => (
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
                {c.recommended && coordinators.length > 1 && (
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
            {another ? t("Créer le réseau") : t("Activer le Zigbee")}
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
    refetchInterval: (q) =>
      q.state.data?.networks.some((n) => n.moving) ? 3000 : false,
  })
  const [typed, setTyped] = useState<string>()
  const move = useMutation({
    mutationFn: ({ to, network }: { to: string; network: number }) =>
      api.moveZigbeeCoordinator(to, network),
    onSuccess: (s) => {
      qc.setQueryData(["zigbee-setup"], s)
      setTyped(undefined)
      toast.success(t("Le Zigbee redémarre avec la nouvelle adresse."))
    },
    onError: (e) => toast.error(errorText(e)),
  })
  // Only the module of a network of the radio container, with a coordinator on the network.
  const data = setup.data?.networks.find(
    (n) => n.host === host && n.configured && n.coordinator
  )
  if (!data?.coordinator) return null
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
            move.mutate({ to: value.trim(), network: data.id })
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
export function ZigbeePairCard({
  bridge,
  title,
  children,
}: {
  bridge: DeviceView
  /** In place of « Ajouter des appareils Zigbee », when the card lists the devices too. */
  title?: string
  /** The devices of the network, under those joining it. */
  children?: ReactNode
}) {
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
          <CardTitle>{title ?? t("Ajouter des appareils Zigbee")}</CardTitle>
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
      {(pairing || joining.length > 0 || children) && (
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
          {children}
        </CardContent>
      )}
    </Card>
  )
}

/** `host` of `host:port`. */
export const hostOf = (address: string) => address.replace(/:\d+$/, "")
