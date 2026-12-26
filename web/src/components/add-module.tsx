import { useEffect, useMemo, useRef, useState } from "react"
import { Link } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  AirVent,
  ArrowLeft,
  Blinds,
  CalendarDays,
  Cctv,
  ChevronRight,
  Cloud,
  Download,
  Gauge,
  Globe,
  Lightbulb,
  Link2,
  Loader2,
  Plug,
  Plus,
  Puzzle,
  RefreshCw,
  Search,
  Speaker,
  Zap,
  type LucideIcon,
} from "lucide-react"
import { toast } from "sonner"
import type {
  AccountView,
  FoundProduct,
  ModuleManifest,
  SourceView,
} from "@/lib/api"
import { api } from "@/lib/api"
import { ADD_PRODUCT, useAdding } from "@/lib/adding"
import { errorText } from "@/lib/format"
import { lang, t } from "@/lib/i18n"
import {
  MODULE_FAMILIES,
  catalog,
  inUse,
  modelsToTell,
  onlyPrices,
  search,
  withAccount,
  type CatalogEntry,
  type Family,
  type Hit,
} from "@/lib/module-catalog"
import { useContractModules } from "@/components/electricity/hooks"
import { useManifests } from "@/lib/use-manifests"
import { cn } from "@/lib/utils"
import { AccountDetail, kindOf } from "@/components/account"
import { BrandTile } from "@/components/brand-tile"
import {
  AddWithConfig,
  extraFields,
  useDrivers,
} from "@/components/module-config"
import { MqttBrokerCard, ZWaveSetupCard } from "@/components/mqtt-broker"
import { ZigbeeSetupCard } from "@/components/zigbee-setup"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"

/** The icon of a module without a brand of its own. */
const FAMILY_ICON: Record<Family, LucideIcon> = {
  lights: Lightbulb,
  plugs: Plug,
  covers: Blinds,
  climate: AirVent,
  energy: Zap,
  cameras: Cctv,
  media: Speaker,
  sensors: Gauge,
  services: CalendarDays,
  other: Puzzle,
}

/** A module found by mDNS only: its hardware listens on a port of its own (HomeKit). */
const ownPort = (m: ModuleManifest | undefined) =>
  !!m?.discovery?.mdns?.length && !m.discovery.tcp?.length

/** The characters of a typed code that count: digits, or hexadecimal ones. */
const codeChars = (code: string, alphabet: "digits" | "hex") =>
  code.replace(alphabet === "hex" ? /[^0-9a-f]/gi : /\D/g, "")

/** A product typed by its address, as if the search had found it (a Hue bridge, a HomeKit accessory). */
function typed(driver: string, label: string, host: string): FoundProduct {
  return {
    brand: driver,
    driver,
    model: label,
    host,
    port: Number(host.split(":")[1] ?? 80),
    mac: null,
    device_id: null,
    firmware: null,
    note: null,
    supported: true,
    flags: 0,
    added: false,
  }
}

function Logo({
  id,
  family,
  className,
}: {
  id: string
  family?: Family
  className?: string
}) {
  const Icon = id === "internet" ? Globe : FAMILY_ICON[family ?? "other"]
  return (
    <BrandTile
      id={id}
      className={cn("size-11 rounded-lg", className)}
      logoClassName="size-6"
      tone="bg-primary/15 text-primary"
      fallback={<Icon className="size-5" />}
    />
  )
}

/** A module of the grid; the hardware searched, when it is not in its name, is told under it. */
function ModuleTile({ hit, onClick }: { hit: Hit; onClick: () => void }) {
  const { entry, model } = hit
  const sub = model ?? (entry.used ? t("Ajouté") : null)
  return (
    <button
      type="button"
      onClick={onClick}
      className="flex min-h-28 flex-col items-center gap-2 rounded-2xl border px-2 pt-3.5 pb-2.5 text-center transition-colors hover:bg-muted/60 focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
    >
      <Logo id={entry.id} family={entry.families[0]} />
      <span className="w-full text-[13px] leading-tight font-medium wrap-break-word">
        {entry.manifest.name[lang()]}
        {sub && (
          <span className="mt-0.5 line-clamp-2 block text-xs font-normal text-muted-foreground">
            {sub}
          </span>
        )}
      </span>
    </button>
  )
}

/** What to do on the device itself to let Breezone in. */
const BUTTON_PAIRING: Record<string, string> = {
  hue: "Appuyez sur le bouton rond, au centre du pont Hue, puis cliquez sur « Ajouter » dans les 30 secondes. Vos lampes, pièces et scènes restent comme dans l'application Hue.",
  freebox:
    "Cliquez sur « Ajouter », puis acceptez Breezone sur l'écran de la Freebox dans les 40 secondes, avec la flèche ou ✓.",
  nuki: "Cliquez sur « Ajouter », puis appuyez sur le bouton du bridge Nuki dans les 30 secondes.",
  nanoleaf:
    "Maintenez le bouton marche du contrôleur Nanoleaf 5 à 7 secondes, jusqu'à ce que ses voyants clignotent, puis cliquez sur « Ajouter » dans les 30 secondes.",
  bond: "Débranchez le Bond Bridge, rebranchez-le, puis cliquez sur « Ajouter » dans les 10 minutes.",
  huesyncbox:
    "Maintenez le bouton de la Sync Box environ 3 secondes, jusqu'à ce que son voyant clignote en vert, puis cliquez sur « Ajouter ».",
}
const ON_THE_TV =
  "Cliquez sur « Ajouter », puis acceptez Breezone sur l'écran du téléviseur avec sa télécommande, dans les 30 secondes."

/** The account of its maker that a local module can use (its key, its token): linked from here. */
function MakerAccount({ a }: { a: AccountView }) {
  const modules = useQuery({ queryKey: ["modules"], queryFn: api.modules })
  const [open, setOpen] = useState(false)
  const { title } = kindOf(a, modules.data)
  if (a.connected)
    return (
      <p className="text-sm text-muted-foreground">
        {t("Compte {name} connecté", { name: title })}
      </p>
    )
  return (
    <div className="grid gap-3 rounded-2xl border p-3">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex items-center gap-2 text-left font-medium"
      >
        <Cloud className="size-4 text-primary" />
        <span className="flex-1">
          {t("Connecter le compte {name}", { name: title })}
        </span>
        <ChevronRight
          className={cn("size-4 transition-transform", open && "rotate-90")}
        />
      </button>
      {open && <AccountDetail a={a} enabled={a.enabled} />}
    </div>
  )
}

/**
 * Adding a module: what the network search found, then every module there is, by brand; the form of
 * the one chosen takes the place of the list.
 */
export function AddModuleDialog({
  open,
  onClose,
  product,
  found,
  initial,
  onAdded,
  onShow,
}: {
  open: boolean
  onClose: () => void
  /** The product chosen elsewhere: the dialog only adds that one, without a search. */
  product?: FoundProduct
  /** What a search made elsewhere found: shown until another is asked for. */
  found?: FoundProduct[]
  /** The module, or the family, shown first. */
  initial?: string
  onAdded?: (s: SourceView) => void
  /** Shows what was added: the id of its source, or of its account. */
  onShow?: (id: string) => void
}) {
  const qc = useQueryClient()
  const manifestOf = useManifests()
  const drivers = useDrivers()
  const modules = useQuery({
    queryKey: ["modules"],
    queryFn: api.modules,
    enabled: open,
  })
  const accounts = useQuery({
    queryKey: ["accounts"],
    queryFn: api.accounts,
    enabled: open,
  })
  const sources = useQuery({
    queryKey: ["sources"],
    queryFn: api.sources,
    enabled: open,
  })
  // Without the internet, the modules of this server are enough.
  const library = useQuery({
    queryKey: ["modules-library"],
    queryFn: () => api.moduleLibrary(false),
    retry: false,
    enabled: open && !product,
  })
  const prices = useContractModules(open)
  const entries = useMemo(
    () =>
      catalog(
        modules.data ?? [],
        library.data?.modules ?? [],
        accounts.data ?? [],
        sources.data ?? [],
        prices
      ),
    [modules.data, library.data, accounts.data, sources.data, prices]
  )

  const [query, setQuery] = useState("")
  // Undefined until something is chosen here: what the dialog was opened for.
  const [familyChosen, setFamily] = useState<Family | null>()
  const [moduleChosen, setModule] = useState<{
    id: string
    product?: FoundProduct
  } | null>()
  const family =
    familyChosen !== undefined
      ? familyChosen
      : (MODULE_FAMILIES.find((f) => f.id === initial)?.id ?? null)
  const chosen =
    moduleChosen !== undefined
      ? moduleChosen
      : initial && entries.some((e) => e.id === initial)
        ? { id: initial }
        : null

  // Looked for by the server: the address that works depends on the network Breezone runs on.
  const matterServer = useQuery({
    queryKey: ["matter-server"],
    queryFn: api.matterServer,
    enabled: open && chosen?.id === "matter" && !chosen.product,
    retry: false,
    gcTime: 0,
    refetchOnWindowFocus: false,
  })
  const matterHost =
    chosen?.id === "matter" ? (matterServer.data?.host ?? undefined) : undefined

  const [subnet, setSubnet] = useState("")
  const [choosingNetwork, setChoosingNetwork] = useState(false)
  const [showAdded, setShowAdded] = useState(false)
  const scan = useMutation({
    mutationFn: () => api.scanProducts(subnet.trim() || undefined),
    onError: (e) => toast.error(errorText(e)),
  })
  useEffect(() => {
    if (open && !product && !found?.length && !scan.data && !scan.isPending)
      scan.mutate()
    // Once per opening.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open])

  // An accessory being paired by its code, and the code typed.
  const [pairing, setPairing] = useState<FoundProduct | null>(null)
  const [code, setCode] = useState("")
  const [host, setHost] = useState("")
  // Leaving the pairing started gives it up: the accessory is free again.
  const pairingHost = pairing?.host
  const pairingDriver = pairing?.driver ?? ""
  useEffect(() => {
    if (!pairingHost) return
    return () => {
      api
        .pairingStep<void>(pairingDriver, "cancel", { host: pairingHost })
        .catch(() => {})
    }
  }, [pairingHost, pairingDriver])

  const show = (next: { id: string; product?: FoundProduct } | null) => {
    setModule(next)
    setPairing(null)
    setHost(next?.product?.host ?? "")
  }
  const close = () => {
    setModule(undefined)
    setFamily(undefined)
    setPairing(null)
    setHost("")
    setQuery("")
    setShowAdded(false)
    onClose()
  }
  // An addition may end once the dialog is closed: it then moves nothing on the page.
  const opened = useRef(open)
  useEffect(() => {
    opened.current = open
    return () => {
      opened.current = false
    }
  }, [open])
  const refreshSources = () => {
    for (const key of ["sources", "ui-pages", "devices"])
      qc.invalidateQueries({ queryKey: [key] })
  }
  const finish = (id: string) => {
    const here = opened.current
    close()
    if (here) onShow?.(id)
  }
  const added = (s: SourceView, text?: string) => {
    onAdded?.(s)
    toast.success(
      text ??
        (s.status.state === "online"
          ? t("« {name} » ajouté", { name: s.name })
          : t("« {name} » ajouté, mais ne répond pas pour l'instant", {
              name: s.name,
            }))
    )
    refreshSources()
    finish(String(s.id))
  }

  const isAdding = useAdding()
  const add = useMutation({
    mutationKey: ADD_PRODUCT,
    mutationFn: (p: {
      driver: string
      name: string
      host?: string
      device_id?: string | null
    }) =>
      api.createSource({
        driver: p.driver,
        name: p.name,
        config: {
          ...(p.host ? { host: p.host } : {}),
          ...(p.device_id ? { device_id: p.device_id } : {}),
        },
      }),
    onSuccess: (s) => added(s),
    onError: (e) => toast.error(errorText(e)),
  })
  const link = useMutation({
    mutationKey: ADD_PRODUCT,
    mutationFn: (p: FoundProduct) =>
      api.pairingStep(p.driver, "link", { host: p.host }, p.model),
    onSuccess: (s) => added(s, t("« {name} » ajouté", { name: s.name })),
    onError: (e) => toast.error(errorText(e)),
  })
  const start = useMutation({
    mutationFn: (p: FoundProduct) =>
      api.pairingStep<void>(p.driver, "start", {
        host: p.host,
        flags: p.flags,
      }),
    onError: (e) => {
      toast.error(errorText(e))
      setPairing(null)
    },
  })
  const startPairing = (p: FoundProduct) => {
    setPairing(p)
    setCode("")
    start.mutate(p)
  }
  const pair = useMutation({
    mutationKey: ADD_PRODUCT,
    mutationFn: (p: FoundProduct) =>
      api.pairingStep(
        p.driver,
        "finish",
        { host: p.host, code, flags: p.flags },
        p.model
      ),
    onSuccess: (s) => added(s, t("« {name} » appairé", { name: s.name })),
    onError: (e, p) => {
      toast.error(errorText(e))
      // The accessory ends the pairing on a wrong code: a new one starts (and shows a new code).
      if (opened.current) startPairing(p)
    },
  })
  const enable = useMutation({
    mutationFn: (kind: string) => api.setAccountEnabled(kind, true),
    onSuccess: (a) => {
      for (const key of ["accounts", "weather"])
        qc.invalidateQueries({ queryKey: [key] })
      finish(a.kind)
    },
    onError: (e) => toast.error(errorText(e)),
  })

  // A module of the library: installed first, then added as the others.
  const [installed, setInstalled] = useState(false)
  const installing = useMutation({
    mutationFn: (p: { id: string; repository?: number }) =>
      api.installModule(p.id, p.repository),
    onSuccess: async (m) => {
      toast.success(
        t("Module {name} installé", { name: m.manifest.name[lang()] })
      )
      // Its form and its account come with it.
      await Promise.all(
        ["modules", "drivers", "accounts", "modules-library"].map((key) =>
          qc.invalidateQueries({ queryKey: [key] })
        )
      )
      if (product) setInstalled(true)
      else if (!chosen) scan.mutate()
    },
    onError: (e) => toast.error(errorText(e)),
  })

  const products = product
    ? [installed ? { ...product, install: undefined } : product]
    : (scan.data?.products ?? found ?? [])

  const begin = (p: FoundProduct) => {
    const m = manifestOf(p.driver)
    const info = drivers.data?.find((d) => d.id === p.driver)
    if (withAccount(m) || m?.pairing === "button") {
      show({ id: p.driver, product: p })
    } else if (m?.pairing === "code") {
      show({ id: p.driver, product: p })
      startPairing(p)
    } else if (extraFields(info).length > 0) {
      show({ id: p.driver, product: p })
    } else
      add.mutate({
        driver: p.driver,
        name: p.model,
        host: p.host,
        device_id: p.device_id,
      })
  }
  // Already chosen where the dialog was opened: what it asks for is shown at once.
  const chosenOnce = useRef(false)
  const ready =
    open &&
    product?.supported &&
    (!product.install || installed) &&
    !!manifestOf(product.driver) &&
    (withAccount(manifestOf(product.driver)) ||
      !!drivers.data?.some((d) => d.id === product.driver))
  useEffect(() => {
    if (!ready || !product || chosenOnce.current) return
    chosenOnce.current = true
    begin(product)
    // Once, when its module is known.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [ready])

  const action = (p: FoundProduct) => {
    if (p.added) return <Badge variant="secondary">{t("Déjà ajouté")}</Badge>
    if (isAdding(p))
      return (
        <Button size="sm" disabled>
          <Loader2 className="animate-spin" /> {t("Ajout…")}
        </Button>
      )
    if (p.install)
      return (
        <Button
          size="sm"
          disabled={installing.isPending}
          onClick={() =>
            installing.mutate({
              id: p.driver,
              repository: p.install?.repository,
            })
          }
        >
          {installing.isPending ? (
            <Loader2 className="animate-spin" />
          ) : (
            <Download />
          )}
          {p.install.official
            ? t("Installer le module")
            : t("Installer (non officiel · {name})", {
                name: p.install.repository_name,
              })}
        </Button>
      )
    if (p.brand === "airzone")
      return (
        <span className="text-xs text-muted-foreground">
          {t("Module Airzone")}
        </span>
      )
    const m = manifestOf(p.driver)
    if (withAccount(m))
      return (
        <Button size="sm" variant="outline" onClick={() => begin(p)}>
          <Cloud /> {t("Connecter")}
        </Button>
      )
    if (!p.supported)
      return (
        <Badge variant="outline">
          {m?.pairing === "code"
            ? t("Appairé ailleurs")
            : t("Non pris en charge")}
        </Badge>
      )
    return (
      <Button size="sm" disabled={add.isPending} onClick={() => begin(p)}>
        {m?.pairing === "code" ? (
          <>
            <Link2 /> {t("Appairer")}
          </>
        ) : (
          <>
            <Plus /> {t("Ajouter")}
          </>
        )}
      </Button>
    )
  }
  const row = (p: FoundProduct) => (
    <div
      key={`${p.brand}-${p.host}`}
      className="flex items-center gap-3 rounded-2xl border p-3"
    >
      <Logo
        id={p.driver}
        family={entries.find((e) => e.id === p.driver)?.families[0]}
        className="size-10"
      />
      <div className="min-w-0 flex-1">
        <div className="font-medium wrap-break-word">{p.model}</div>
        <div className="line-clamp-2 text-xs text-muted-foreground">
          {[p.host, p.note].filter(Boolean).join(" · ")}
        </div>
      </div>
      {action(p)}
    </div>
  )

  const entry = chosen ? entries.find((e) => e.id === chosen.id) : undefined

  /** What the module chosen asks for. */
  const form = (e: CatalogEntry) => {
    const m = e.manifest
    const name = m.name[lang()]
    if (e.install) {
      const { repository } = e.install
      return (
        <div>
          <Button
            disabled={installing.isPending}
            onClick={() =>
              installing.mutate({ id: e.id, repository: repository.id })
            }
          >
            {installing.isPending ? (
              <Loader2 className="animate-spin" />
            ) : (
              <Download />
            )}
            {repository.official
              ? t("Installer le module")
              : t("Installer (non officiel · {name})", {
                  name: repository.name,
                })}
          </Button>
        </div>
      )
    }
    const account = accounts.data?.find((a) => a.kind === e.id)
    if (account?.service && !inUse(account))
      return (
        <div>
          <Button
            disabled={enable.isPending}
            onClick={() => enable.mutate(e.id)}
          >
            {enable.isPending ? <Loader2 className="animate-spin" /> : <Plus />}
            {t("Ajouter")}
          </Button>
        </div>
      )
    if (account && onlyPrices(m))
      return (
        <div>
          <Button asChild variant="outline">
            <Link to="/settings?tab=electricity">
              <Zap /> {t("Choisir l'offre du contrat")}
            </Link>
          </Button>
        </div>
      )
    if (account)
      return (
        <AccountDetail
          key={account.kind}
          a={account}
          enabled={account.enabled}
          removable={false}
          onConnected={() => finish(account.kind)}
        />
      )
    const info = drivers.data?.find((d) => d.id === e.id)
    if (!info) return <Loader2 className="size-5 animate-spin" />
    const from = chosen?.product
    const helpers = (accounts.data ?? []).filter((a) =>
      m.requires?.accounts?.includes(a.kind)
    )
    const address = host.trim()
    const target = from ?? typed(e.id, name, address)
    return (
      <>
        {e.id === "zigbee2mqtt" && <ZigbeeSetupCard onDone={added} />}
        {e.id === "mqtt" && <MqttBrokerCard onDone={added} />}
        {e.id === "mqtt" && <ZWaveSetupCard onDone={added} />}
        {helpers.map((a) => (
          <MakerAccount key={a.kind} a={a} />
        ))}
        {m.pairing === "button" || m.pairing === "code" ? (
          <form
            className="grid gap-4"
            onSubmit={(ev) => {
              ev.preventDefault()
              if (m.pairing === "button") link.mutate(target)
              else if (pairing) pair.mutate(pairing)
              else startPairing(target)
            }}
          >
            {!from && !pairing && (
              <div className="grid gap-1.5">
                <Label htmlFor="module-host">{t("Adresse IP ou nom")}</Label>
                <Input
                  id="module-host"
                  value={host}
                  placeholder={
                    ownPort(m) ? "192.168.1.30:5001" : "192.168.1.40"
                  }
                  onChange={(ev) => setHost(ev.target.value)}
                />
                {ownPort(m) && (
                  <p className="text-xs text-muted-foreground">
                    {t(
                      "Avec son port HomeKit : l'adresse IP, deux-points, puis le port (souvent dans l'application du fabricant, ou trouvé par la recherche)."
                    )}
                  </p>
                )}
              </div>
            )}
            {m.pairing === "button" ? (
              <>
                <p className="text-sm text-muted-foreground">
                  {t(BUTTON_PAIRING[e.id] ?? ON_THE_TV)}
                </p>
                <div>
                  <Button
                    type="submit"
                    disabled={link.isPending || (!from && !address)}
                  >
                    {link.isPending ? (
                      <Loader2 className="animate-spin" />
                    ) : (
                      <Plus />
                    )}
                    {t("Ajouter")}
                  </Button>
                </div>
              </>
            ) : (
              pairingForm(m, from, address)
            )}
          </form>
        ) : e.id === "matter" && !from && matterServer.isLoading ? (
          <div className="flex items-center gap-2 text-sm text-muted-foreground">
            <Loader2 className="size-4 animate-spin" />
            {t("Recherche du serveur Matter…")}
          </div>
        ) : (
          <AddWithConfig
            key={`${e.id}-${from?.host ?? ""}`}
            plain
            info={info}
            name={from?.model ?? name}
            host={from?.host ?? matterHost}
            deviceId={from?.device_id}
            mac={from?.mac}
            note={
              e.id === "matter" && !from && !matterHost
                ? t(
                    "Le serveur Matter n'a pas été trouvé sur la machine de Breezone. Pour l'y installer : mettez COMPOSE_PROFILES=matter dans le fichier .env, puis relancez Breezone. S'il tourne ailleurs, indiquez son adresse."
                  )
                : from?.note
            }
            onDone={(s) => added(s)}
          />
        )}
      </>
    )
  }

  /** The code of an accessory, once its pairing is started. */
  const pairingForm = (
    m: ModuleManifest,
    from: FoundProduct | undefined,
    address: string
  ) => {
    // The code the module asks for: HomeKit's 8 digits unless its manifest says otherwise.
    const asked = m.pairing_code
    const length = asked?.length ?? 8
    const alphabet = asked?.alphabet ?? "digits"
    if (!pairing)
      return (
        <div>
          <Button
            type="submit"
            disabled={
              !from &&
              // A HomeKit accessory listens on a port of its own.
              (!address || (ownPort(m) && !/:\d+$/.test(address)))
            }
          >
            <Link2 /> {t("Appairer")}
          </Button>
        </div>
      )
    return (
      <>
        <p className="text-sm text-muted-foreground">
          {asked?.help
            ? asked.help[lang()]
            : t(
                "Saisissez le code HomeKit à 8 chiffres : celui qui vient de s'afficher sur l'écran de l'appareil s'il en a un, sinon celui imprimé sur l'appareil ou sa notice. Rien ne change dans l'application du fabricant : vos équipements restent configurés comme aujourd'hui."
              )}
        </p>
        {start.isPending ? (
          <div className="flex items-center gap-2 text-sm text-muted-foreground">
            <Loader2 className="size-4 animate-spin" />
            {t("Démarrage de l'appairage…")}
          </div>
        ) : (
          <div className="flex flex-wrap gap-2">
            <Input
              value={code}
              autoFocus
              inputMode={alphabet === "hex" ? "text" : "numeric"}
              autoComplete="off"
              placeholder={
                asked
                  ? (alphabet === "hex" ? "A1B2C3D4E5F6" : "1234567890").slice(
                      0,
                      length
                    )
                  : "123-45-678"
              }
              aria-label={t("Code d'appairage")}
              className="w-40 font-mono uppercase"
              onChange={(ev) => setCode(ev.target.value)}
            />
            <Button
              type="submit"
              disabled={
                pair.isPending ||
                !start.isSuccess ||
                codeChars(code, alphabet).length !== length
              }
            >
              {pair.isPending ? (
                <Loader2 className="animate-spin" />
              ) : (
                <Link2 />
              )}
              {t("Appairer")}
            </Button>
          </div>
        )}
      </>
    )
  }

  const detail = (e: CatalogEntry) => {
    const account = accounts.data?.find((a) => a.kind === e.id)
    // An account says better what it is for than the module does.
    const description = account
      ? kindOf(account, modules.data).description
      : e.manifest.description?.[lang()]
    const models = modelsToTell(e.manifest)
    return (
      <div className="grid gap-4">
        {description && (
          <p className="text-sm text-muted-foreground">{description}</p>
        )}
        {models.length > 0 && !chosen?.product && (
          <details className="text-sm text-muted-foreground">
            <summary className="cursor-pointer font-medium">
              {t("Modèles compatibles")}
            </summary>
            <ul className="mt-2 grid list-disc gap-1 pl-5">
              {models.map((x) => (
                <li key={x}>{x}</li>
              ))}
            </ul>
          </details>
        )}
        {form(e)}
      </div>
    )
  }

  const news = products.filter((p) => !p.added)
  const already = products.filter((p) => p.added)
  const hits = search(entries, query, family)
  const all = !query.trim() && !family
  const familyLabel = MODULE_FAMILIES.find((f) => f.id === family)?.label

  return (
    <Dialog open={open} onOpenChange={(o) => !o && close()}>
      <DialogContent
        className={cn(
          "flex flex-col gap-0 overflow-hidden p-0",
          product ? "sm:max-w-xl" : "h-176 sm:max-w-[51rem]"
        )}
      >
        <DialogHeader className="shrink-0 gap-3 p-4 pb-3 sm:px-6 sm:pt-5">
          <div className="flex min-h-8 items-center gap-3 pr-8">
            {entry && !product && (
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label={t("Retour")}
                onClick={() => show(null)}
              >
                <ArrowLeft />
              </Button>
            )}
            {entry && (
              <Logo
                id={entry.id}
                family={entry.families[0]}
                className="size-10"
              />
            )}
            <DialogTitle className="min-w-0 flex-1">
              {product
                ? t("Ajouter « {name} »", { name: product.model })
                : entry
                  ? (chosen?.product?.model ?? entry.manifest.name[lang()])
                  : t("Ajouter un module")}
            </DialogTitle>
          </div>
          <DialogDescription
            className={cn(!chosen?.product && !product && "sr-only")}
          >
            {(product ?? chosen?.product)?.host ??
              t("Les appareils trouvés sur votre réseau, ou par leur marque.")}
          </DialogDescription>
          {!entry && !product && (
            <>
              <div className="relative">
                <Search className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
                <Input
                  type="search"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={t("Rechercher une marque ou un appareil")}
                  aria-label={t("Rechercher une marque ou un appareil")}
                  className="pl-9"
                />
              </div>
              <div
                role="group"
                aria-label={t("Catégories")}
                className="flex [scrollbar-width:none] gap-1 overflow-x-auto sm:flex-wrap"
              >
                {[{ id: null, label: t("Tout") }, ...MODULE_FAMILIES].map(
                  (f) => (
                    <button
                      key={f.id ?? "all"}
                      type="button"
                      aria-pressed={family === f.id}
                      onClick={() => setFamily(f.id)}
                      className={cn(
                        "shrink-0 rounded-lg px-2 py-1 text-[13px] font-medium transition-colors focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none",
                        family === f.id
                          ? "bg-primary text-primary-foreground"
                          : "bg-muted text-muted-foreground hover:text-foreground"
                      )}
                    >
                      {f.label}
                    </button>
                  )
                )}
              </div>
            </>
          )}
        </DialogHeader>
        {entry && (
          <div className="min-h-0 flex-1 overflow-y-auto p-4 pt-1 sm:px-6 sm:pb-6">
            {detail(entry)}
          </div>
        )}
        {!entry && product && (
          <div className="p-4 pt-1 sm:px-6 sm:pb-6">{products.map(row)}</div>
        )}
        {!product && (
          // Kept while a module is shown: coming back finds the list where it was.
          <div
            className={cn(
              "min-h-0 flex-1 content-start gap-3 overflow-y-auto p-4 pt-1 sm:px-6 sm:pb-6",
              entry ? "hidden" : "grid"
            )}
          >
            {all && (
              <section className="grid gap-2">
                <div className="flex items-center gap-1">
                  <h3 className="flex-1 font-medium whitespace-nowrap">
                    {t("Trouvés sur votre réseau")}{" "}
                    {news.length > 0 && (
                      <span className="font-normal text-muted-foreground">
                        {news.length}
                      </span>
                    )}
                  </h3>
                  <Button
                    variant="ghost"
                    size="sm"
                    aria-expanded={choosingNetwork}
                    onClick={() => setChoosingNetwork(!choosingNetwork)}
                  >
                    {t("Réseau")}
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    disabled={scan.isPending}
                    aria-label={t("Rechercher")}
                    onClick={() => scan.mutate()}
                  >
                    <RefreshCw
                      className={scan.isPending ? "animate-spin" : ""}
                    />
                    <span className="max-sm:hidden">{t("Rechercher")}</span>
                  </Button>
                </div>
                {choosingNetwork && (
                  <Input
                    value={subnet}
                    placeholder={scan.data?.subnet ?? "192.168.1.0/24"}
                    aria-label={t("Réseau")}
                    className="max-w-xs"
                    onChange={(e) => setSubnet(e.target.value)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" && !scan.isPending) scan.mutate()
                    }}
                  />
                )}
                {scan.isPending && (
                  <p className="text-sm text-muted-foreground">
                    {t("Recherche sur le réseau… (une demi-minute environ)")}
                  </p>
                )}
                {scan.data && !scan.isPending && products.length === 0 && (
                  <p className="text-sm text-muted-foreground">
                    {t("Aucun produit trouvé sur {subnet}.", {
                      subnet: scan.data.subnet,
                    })}
                  </p>
                )}
                {(news.length > 0 || showAdded) && (
                  <div className="grid gap-2 sm:grid-cols-2">
                    {news.map(row)}
                    {showAdded && already.map(row)}
                  </div>
                )}
                {already.length > 0 && (
                  <button
                    type="button"
                    aria-expanded={showAdded}
                    onClick={() => setShowAdded(!showAdded)}
                    className="justify-self-start text-sm text-muted-foreground hover:text-foreground"
                  >
                    {showAdded
                      ? t("Masquer les appareils déjà ajoutés")
                      : t("Afficher les appareils déjà ajoutés ({n})", {
                          n: already.length,
                        })}
                  </button>
                )}
              </section>
            )}
            {modules.isLoading ? (
              <Loader2 className="size-5 animate-spin text-muted-foreground" />
            ) : hits.length > 0 ? (
              <section className="grid gap-2">
                <h3 className="font-medium">
                  {all ? t("Tous les modules") : (familyLabel ?? t("Modules"))}{" "}
                  <span className="font-normal text-muted-foreground">
                    {hits.length}
                  </span>
                </h3>
                <div className="grid grid-cols-[repeat(auto-fill,minmax(6.75rem,1fr))] gap-2 sm:grid-cols-[repeat(auto-fill,minmax(8rem,1fr))]">
                  {hits.map((hit) => (
                    <ModuleTile
                      key={hit.entry.id}
                      hit={hit}
                      onClick={() => show({ id: hit.entry.id })}
                    />
                  ))}
                </div>
              </section>
            ) : (
              <p className="py-8 text-center text-sm text-muted-foreground">
                {query.trim()
                  ? t("Aucun module ne correspond à « {query} ».", {
                      query: query.trim(),
                    })
                  : t("Aucun module.")}
              </p>
            )}
          </div>
        )}
      </DialogContent>
    </Dialog>
  )
}
