import { useMemo, useRef, useState, type ReactNode } from "react"
import { Link, useSearchParams } from "react-router"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import {
  ArrowRight,
  Check,
  ChevronDown,
  Clock,
  Clapperboard,
  DoorOpen,
  FileArchive,
  Info,
  KeyRound,
  Loader2,
  Network,
  Puzzle,
  Radio,
  TriangleAlert,
  Upload,
  Workflow,
} from "lucide-react"
import { toast } from "sonner"
import { ApiError, currentUser } from "@/lib/api"
import { brand } from "@/lib/brands"
import { errorText } from "@/lib/format"
import { lang, locale, t, tn } from "@/lib/i18n"
import {
  analyzeBackup,
  containerOf,
  importable,
  importableAutomations,
  importableScenes,
  importApi,
  planRooms,
  type ImportIntegration,
  type ImportReport,
  type ImportRun,
  type ImportTask,
  type Words,
  type RadioContainers,
  type RadioKind,
} from "@/lib/import-home"
import { domainName } from "@/lib/integration-request"
import { useOwnRooms } from "@/lib/selected-installation"
import { cn } from "@/lib/utils"
import { Brand } from "@/components/brand"
import { BrandTile } from "@/components/brand-tile"
import { ImportSources } from "@/components/import-source"
import { sourceInfo, type SourceInfo } from "@/lib/import-sources"
import {
  canRequest,
  IntegrationRequest,
} from "@/components/integration-request"
import { StepRail } from "@/components/step-rail"
import { Alert, AlertDescription } from "@/components/ui/alert"
import { Badge } from "@/components/ui/badge"
import { Button } from "@/components/ui/button"
import { Checkbox } from "@/components/ui/checkbox"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import { Switch } from "@/components/ui/switch"

const STEPS = [
  { label: t("Source") },
  { label: t("Sauvegarde") },
  { label: t("Rapport") },
  { label: t("Choix") },
  { label: t("Import") },
]

/** « 1,2 Go » */
function size(bytes: number) {
  const units = [t("o"), t("Ko"), t("Mo"), t("Go"), t("To")]
  let n = bytes
  let u = 0
  while (n >= 1000 && u < units.length - 1) {
    n /= 1000
    u++
  }
  return `${n.toLocaleString(locale(), { maximumFractionDigits: n < 10 && u > 1 ? 1 : 0 })} ${units[u]}`
}

const moduleName = (i: ImportIntegration) =>
  i.module_name?.[lang()] ?? (i.module ? brand(i.module) : "Airzone")

/** The name the box gave it, else that of its brand. */
const titleOf = (i: ImportIntegration) =>
  i.title || (i.module ? brand(i.module) : i.domain)

function Tile({ id }: { id: string | null }) {
  return (
    <BrandTile
      id={id ?? undefined}
      fallback={<Puzzle className="size-4" />}
      tone="bg-muted text-muted-foreground"
      className="size-9 rounded-xl"
      logoClassName="size-4.5"
    />
  )
}

function Figure({ value, label }: { value: number; label: string }) {
  return (
    <div className="rounded-2xl bg-muted/50 px-4 py-3">
      <div className="text-2xl font-bold tracking-tight tabular-nums">
        {value}
      </div>
      <div className="text-xs text-muted-foreground">{label}</div>
    </div>
  )
}

function Note({ children }: { children: ReactNode }) {
  return (
    <div className="flex items-start gap-2.5 rounded-2xl bg-muted/50 px-3.5 py-3 text-sm text-muted-foreground">
      <Info className="mt-0.5 size-4 flex-none" />
      <div>{children}</div>
    </div>
  )
}

// ---- Backup -------------------------------------------------------------------------------

function BackupStep({
  source,
  file,
  setFile,
  secret,
  setSecret,
  error,
}: {
  source: SourceInfo
  file: File | null
  setFile: (f: File | null) => void
  secret: string
  setSecret: (k: string) => void
  error: unknown
}) {
  const input = useRef<HTMLInputElement>(null)
  const [over, setOver] = useState(false)
  const reason = error instanceof ApiError ? error.data.reason : undefined
  const aboutKey = reason === "wrong_key" || reason === "key_needed"
  return (
    <div className="grid gap-6 lg:grid-cols-[1.3fr_1fr]">
      <div className="flex min-w-0 flex-col gap-4">
        <button
          type="button"
          onClick={() => input.current?.click()}
          onDragOver={(e) => {
            e.preventDefault()
            setOver(true)
          }}
          onDragLeave={() => setOver(false)}
          onDrop={(e) => {
            e.preventDefault()
            setOver(false)
            setFile(e.dataTransfer.files[0] ?? file)
          }}
          className={cn(
            "flex items-center gap-3 rounded-2xl border p-4 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/50",
            file
              ? "border-border/60 bg-muted/40"
              : "border-dashed border-input",
            over && "border-primary bg-primary/10"
          )}
        >
          <span className="grid size-10 flex-none place-items-center rounded-xl bg-primary/15 text-primary">
            {file ? (
              <FileArchive className="size-5" />
            ) : (
              <Upload className="size-5" />
            )}
          </span>
          <span className="min-w-0">
            <span className="block truncate font-medium">
              {file?.name ?? t("Choisir la sauvegarde")}
            </span>
            <span className="block text-xs text-muted-foreground">
              {file ? size(file.size) : source.drop}
            </span>
          </span>
        </button>
        <input
          ref={input}
          type="file"
          accept={source.accept}
          className="hidden"
          aria-label={t("Choisir la sauvegarde")}
          onChange={(e) => {
            setFile(e.target.files?.[0] ?? file)
            e.target.value = ""
          }}
        />
        {source.key && (
          <div className="grid gap-1.5">
            <Label htmlFor="backup-key">{t("Clé de chiffrement")}</Label>
            <Input
              id="backup-key"
              value={secret}
              autoComplete="off"
              spellCheck={false}
              placeholder="XXXX-XXXX-XXXX-XXXX-XXXX-XXXX-XXXX"
              className="font-mono"
              aria-invalid={aboutKey}
              onChange={(e) => setSecret(e.target.value)}
            />
            <p className="text-xs text-muted-foreground">
              {t(
                "Les sauvegardes récentes sont chiffrées. La clé est dans le kit de secours que Home Assistant vous a fait enregistrer, ou dans Paramètres › Système › Sauvegardes › Paramètres. Laissez vide si la vôtre ne l'est pas."
              )}
            </p>
          </div>
        )}
        {error != null && (
          <Alert variant="destructive">
            <TriangleAlert />
            <AlertDescription>
              {reason === "wrong_key"
                ? t(
                    "La clé ne déchiffre pas cette sauvegarde. Vérifiez-la dans le kit de secours : c'est celle de la sauvegarde, pas votre mot de passe Home Assistant."
                  )
                : errorText(error)}
            </AlertDescription>
          </Alert>
        )}
      </div>
      <div className="flex flex-col gap-3 rounded-2xl bg-muted/40 p-4 text-sm">
        <h2 className="font-medium">{t("Obtenir la sauvegarde")}</h2>
        <ol className="ml-4 list-decimal space-y-2 text-muted-foreground">
          {source.steps.map((s) => (
            <li key={s}>{s}</li>
          ))}
        </ol>
        {source.command && (
          <code className="rounded-xl bg-background/60 p-3 text-xs break-words select-all">
            {source.command}
          </code>
        )}
      </div>
    </div>
  )
}

function Reading({ file, sent }: { file: File; sent: number }) {
  const whole = sent >= file.size
  const percent = file.size ? Math.min(100, (sent / file.size) * 100) : 100
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-3 rounded-2xl border border-border/60 bg-muted/40 p-4">
        <Loader2 className="size-5 flex-none animate-spin text-primary" />
        <div className="min-w-0 flex-1">
          <div className="truncate font-medium">{file.name}</div>
          <div className="text-xs text-muted-foreground">
            {whole
              ? t("Envoyée, lecture en cours…")
              : t("{sent} sur {total}", {
                  sent: size(sent),
                  total: size(file.size),
                })}
          </div>
        </div>
      </div>
      <div
        role="progressbar"
        aria-label={t("Envoi de la sauvegarde")}
        aria-valuenow={Math.round(percent)}
        className="h-2 overflow-hidden rounded-full bg-muted"
      >
        <div
          className="h-full rounded-full bg-primary transition-[width]"
          style={{ width: `${percent}%` }}
        />
      </div>
      <Note>
        {t(
          "L'historique des mesures, souvent la plus grosse partie, passe sans être lu."
        )}
      </Note>
    </div>
  )
}

// ---- Report -------------------------------------------------------------------------------

function StatusBadge({ i }: { i: ImportIntegration }) {
  switch (i.status) {
    case "ready":
      return (
        <Badge variant="outline" className="border-success/40 text-success">
          {t("Repris")}
        </Badge>
      )
    case "install":
      return (
        <Badge variant="outline" className="border-primary/40 text-primary">
          {t("Module à installer")}
        </Badge>
      )
    case "reconnect":
      return (
        <Badge variant="outline" className="border-warning/45 text-warning">
          {i.need === "address" ? t("À ajouter") : t("À reconnecter")}
        </Badge>
      )
    default:
      return <Badge variant="outline">{t("Non géré")}</Badge>
  }
}

function fateText(i: ImportIntegration) {
  switch (i.status) {
    case "ready":
      return t("Son adresse et ses accès sont repris")
    case "install":
      return t("Le module est installé pendant l'import, avec ses accès")
    case "reconnect":
      if (i.need === "account") return t("Son compte est à reconnecter")
      if (i.need === "pair") return t("À associer de nouveau avec Breezone")
      return t("Son adresse ne peut pas être reprise")
    default:
      return t("Pas encore géré par Breezone")
  }
}

const RADIOS = [
  {
    id: "zigbee2mqtt",
    name: "Zigbee2MQTT",
    text: t(
      "Breezone ne sait pas encore déplacer ce réseau. Gardez-le sur l'ancienne box en attendant, ou réappairez ses appareils avec le Zigbee de Breezone."
    ),
    badge: t("Pas encore"),
  },
  {
    id: "zwave_js",
    name: "Z-Wave JS",
    text: t(
      "Le réseau est dans la clé USB : il suffit de la brancher sur la machine de Breezone. Les clés de sécurité ne sont pas reprises, recopiez-les dans Z-Wave JS UI."
    ),
    badge: t("Déplacer la clé"),
  },
  {
    id: "matter",
    name: "Matter",
    text: t(
      "Breezone s'ajoute comme box supplémentaire sur chaque appareil, sans rien retirer à l'ancienne. Il faut un code d'appairage par appareil."
    ),
    badge: t("En parallèle"),
  },
  {
    id: "zha",
    name: "Zigbee",
    text: t(
      "Ce réseau ne peut pas être repris : ces appareils seront à réappairer avec le Zigbee de Breezone. La liste vous attendra à la fin."
    ),
    badge: t("À réappairer"),
  },
] as const

const SHOWN = 6

/** What Breezone lacks to take a radio network over; nothing once it is ready. */
function radioLack(kind: RadioKind, c: RadioContainers): string | null {
  const container = containerOf(kind)
  const state = c[container]
  if (state === null || state === "ready") {
    return container === "matter" && c.thread === "missing"
      ? t(
          "Le service « thread » n'a pas été trouvé : sans lui, les appareils Matter en Thread peuvent rester injoignables."
        )
      : null
  }
  switch (container) {
    case "zigbee":
      return state === "missing"
        ? t(
            "Il manque le conteneur Zigbee de Breezone : ajoutez le service « zigbee » et le volume « radio_setup » à votre docker-compose.yml."
          )
        : t(
            "Le conteneur Zigbee est là : reste à activer le Zigbee depuis le module Zigbee2MQTT."
          )
    case "zwave":
      return state === "missing"
        ? t(
            "Il manque le conteneur Z-Wave de Breezone : ajoutez le service « radio » et le volume « radio_setup » à votre docker-compose.yml."
          )
        : t(
            "Le conteneur Z-Wave est là : reste à activer le Z-Wave depuis le module MQTT."
          )
    case "matter":
      return state === "missing"
        ? t(
            "Les conteneurs « matter » et « thread » n'ont pas été trouvés : mettez COMPOSE_PROFILES=matter dans le fichier .env, puis ajoutez le module Matter. Il faut une machine Linux."
          )
        : t("Les conteneurs Matter sont là : reste à ajouter le module Matter.")
  }
}

/** Whether Breezone is ready for a radio network, and what is missing when it is not. */
function RadioReadiness({
  kind,
  containers,
}: {
  kind: RadioKind
  containers: RadioContainers
}) {
  const lack = radioLack(kind, containers)
  if (!lack && containers[containerOf(kind)] === null) return null
  return (
    <div
      className={cn(
        "mt-1 flex items-start gap-1.5 text-xs",
        lack ? "text-warning" : "text-success"
      )}
    >
      {lack ? (
        <TriangleAlert className="mt-0.5 size-3 flex-none" />
      ) : (
        <Check className="mt-0.5 size-3 flex-none" />
      )}
      <span>{lack ?? t("Breezone est prêt pour ce réseau.")}</span>
    </div>
  )
}

/** What is not taken over, or not whole, and why. */
function Reasons({ notes }: { notes: { name: string; reason: Words }[] }) {
  if (notes.length === 0) return null
  return (
    <details className="mt-1 text-xs">
      <summary className="cursor-pointer text-primary">
        {t("Voir lesquelles, et pourquoi")}
      </summary>
      <ul className="mt-1 ml-4 list-disc text-muted-foreground">
        {notes.map((n, i) => (
          <li key={`${i}-${n.name}`}>
            <span className="text-foreground">{n.name}</span>
            {" : "}
            {n.reason[lang()]}
          </li>
        ))}
      </ul>
    </details>
  )
}

function ReportStep({ report }: { report: ImportReport }) {
  const [all, setAll] = useState(false)
  const scenes = importableScenes(report)
  const automations = importableAutomations(report)
  const lost = {
    scenes: report.scenes.length - scenes.length,
    automations: report.automations.length - automations.length,
  }
  const untaken = [
    ...report.scenes.filter((s) => s.actions === 0),
    ...report.automations,
  ].flatMap(({ name, reason }) => (reason ? [{ name, reason }] : []))
  const list = report.integrations.filter((i) => i.status !== "radio")
  const taken = list.filter((i) => i.status !== "unsupported").length
  const radios = RADIOS.filter((r) => report.radios[r.id] > 0)
  const left = [
    report.left.history && t("l'historique des mesures"),
    t("les tableaux de bord"),
    report.left.addons.length > 0 && t("les modules complémentaires"),
    lost.scenes > 0 && tn(lost.scenes, "{n} scène", "{n} scènes"),
    lost.automations > 0 &&
      tn(lost.automations, "{n} automatisation", "{n} automatisations"),
  ].filter((x): x is string => typeof x === "string")
  return (
    <div className="flex flex-col gap-6">
      <div className="grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] gap-2 sm:gap-3">
        <Figure
          value={report.rooms.length}
          label={
            report.floors.length > 1
              ? tn(
                  report.rooms.length,
                  "pièce sur {floors} étages",
                  "pièces sur {floors} étages",
                  { floors: report.floors.length }
                )
              : tn(report.rooms.length, "pièce", "pièces")
          }
        />
        <Figure
          value={report.devices.taken}
          label={t("appareils gérés sur {total}", {
            total: report.devices.total,
          })}
        />
        <Figure
          value={taken}
          label={t("intégrations gérées sur {total}", { total: list.length })}
        />
        {report.scenes.length + report.automations.length > 0 && (
          <Figure
            value={scenes.length + automations.length}
            label={t("scènes et automatisations reprises sur {total}", {
              total: report.scenes.length + report.automations.length,
            })}
          />
        )}
      </div>

      {report.left.files.length > 0 && (
        <Note>
          {t(
            "Une partie de cette maison est décrite dans des fichiers texte. Ce qu'ils contiennent n'est pas repris :"
          )}{" "}
          <span className="break-words text-foreground">
            {report.left.files.join(", ")}
          </span>
        </Note>
      )}

      {list.length > 0 && (
        <section className="flex flex-col gap-1">
          <h2 className="font-semibold">{t("Intégrations")}</h2>
          <p className="text-sm text-muted-foreground">
            {t("Chacune devient un module Breezone.")}
          </p>
          <ul className="divide-y divide-border/60">
            {(all ? list : list.slice(0, SHOWN)).map((i) => (
              <li
                key={i.id}
                className="grid grid-cols-[2.25rem_minmax(0,1fr)_auto] items-center gap-3 py-3 text-sm md:grid-cols-[2.25rem_minmax(0,1.1fr)_1rem_minmax(0,1.2fr)_9rem]"
              >
                <Tile id={i.module} />
                <div className="min-w-0">
                  <div className="truncate font-medium">{titleOf(i)}</div>
                  <div className="truncate text-xs text-muted-foreground">
                    {[
                      i.domain,
                      i.host,
                      i.devices > 0 &&
                        tn(i.devices, "{n} appareil", "{n} appareils"),
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </div>
                </div>
                <ArrowRight className="hidden size-4 text-muted-foreground md:block" />
                <div className="hidden min-w-0 md:block">
                  <div className="truncate">
                    {i.status === "unsupported" ? "—" : moduleName(i)}
                  </div>
                  <div className="text-xs text-muted-foreground">
                    {fateText(i)}
                  </div>
                </div>
                <div className="justify-self-end">
                  <StatusBadge i={i} />
                </div>
              </li>
            ))}
          </ul>
          {!all && list.length > SHOWN && (
            <Button
              variant="ghost"
              size="sm"
              className="self-start text-primary"
              onClick={() => setAll(true)}
            >
              <ChevronDown />
              {tn(
                list.length - SHOWN,
                "Voir la dernière",
                "Voir les {n} autres"
              )}
            </Button>
          )}
          {canRequest(report.missing) && (
            <div className="mt-3 flex flex-wrap items-center gap-3 rounded-2xl bg-muted/50 px-4 py-3.5 text-sm">
              <div className="min-w-0 flex-[1_1_16rem]">
                <div className="font-medium">
                  {tn(
                    report.missing.integrations.length,
                    "{n} intégration n'est pas encore gérée",
                    "{n} intégrations ne sont pas encore gérées"
                  )}
                </div>
                <div className="text-xs text-muted-foreground">
                  {t("Dites-le-nous : les plus demandées passent en premier.")}
                </div>
              </div>
              <IntegrationRequest
                missing={report.missing}
                label={tn(
                  report.missing.integrations.length,
                  "Demander cette intégration",
                  "Demander ces intégrations"
                )}
              />
            </div>
          )}
        </section>
      )}

      {radios.length > 0 && (
        <section className="flex flex-col gap-1">
          <h2 className="font-semibold">{t("Réseaux radio")}</h2>
          <p className="text-sm text-muted-foreground">
            {t(
              "Une clé radio ne sert qu'à une box à la fois : ces réseaux ne se copient pas."
            )}
          </p>
          <ul className="divide-y divide-border/60">
            {radios.map((r) => (
              <li
                key={r.id}
                className="grid grid-cols-[2.25rem_minmax(0,1fr)] items-start gap-3 py-3 text-sm sm:grid-cols-[2.25rem_minmax(0,1fr)_auto]"
              >
                <span className="grid size-9 place-items-center rounded-xl bg-muted text-muted-foreground">
                  <Radio className="size-4" />
                </span>
                <div>
                  <div className="font-medium">
                    {r.name}
                    {" · "}
                    {tn(report.radios[r.id], "{n} appareil", "{n} appareils")}
                  </div>
                  <div className="text-xs text-muted-foreground">{r.text}</div>
                  <RadioReadiness kind={r.id} containers={report.containers} />
                </div>
                <Badge
                  variant="outline"
                  className="col-start-2 justify-self-start sm:col-start-auto"
                >
                  {r.badge}
                </Badge>
              </li>
            ))}
          </ul>
        </section>
      )}

      <Note>
        <span className="font-medium text-foreground">{t("Pas repris")}</span>
        {" : "}
        {left.join(", ")}.
        {untaken.length > 0 && (
          <>
            {" "}
            {t(
              "Ce qui n'est pas repris vous sera rappelé à la fin, pour le refaire si besoin."
            )}
            <Reasons notes={untaken} />
          </>
        )}
      </Note>
    </div>
  )
}

// ---- Choice -------------------------------------------------------------------------------

function Group({
  icon,
  title,
  detail,
  total,
  chosen,
  onAll,
  children,
}: {
  icon: ReactNode
  title: string
  detail: string
  total: number
  chosen: number
  onAll: (on: boolean) => void
  children: ReactNode
}) {
  const [open, setOpen] = useState(total <= 12)
  return (
    <section className="overflow-hidden rounded-2xl border border-border/60">
      <div className="flex items-center gap-3 bg-muted/40 px-4 py-3">
        <Checkbox
          aria-label={title}
          checked={
            chosen === 0 ? false : chosen === total ? true : "indeterminate"
          }
          onCheckedChange={(v) => onAll(v === true)}
        />
        <span className="text-muted-foreground">{icon}</span>
        <div className="min-w-0 flex-1">
          <h2 className="font-medium">{title}</h2>
          <p className="text-xs text-muted-foreground">{detail}</p>
        </div>
        <Button
          variant="ghost"
          size="icon"
          aria-expanded={open}
          aria-label={open ? t("Replier") : t("Déplier")}
          onClick={() => setOpen((o) => !o)}
        >
          <ChevronDown
            className={cn("transition-transform", open && "rotate-180")}
          />
        </Button>
      </div>
      {open && children}
    </section>
  )
}

function Line({
  checked,
  onChange,
  title,
  detail,
}: {
  checked: boolean
  onChange: (on: boolean) => void
  title: string
  detail: string
}) {
  return (
    <label className="flex cursor-pointer items-center gap-3 border-t border-border/60 py-2.5 pr-4 pl-11 text-sm hover:bg-muted/30">
      <Checkbox
        checked={checked}
        onCheckedChange={(v) => onChange(v === true)}
      />
      <span className="min-w-0 flex-1 truncate">{title}</span>
      <span className="flex-none text-xs text-muted-foreground">{detail}</span>
    </label>
  )
}

type Choice = {
  rooms: Set<string>
  integrations: Set<string>
  scenes: Set<string>
  automations: Set<string>
  floors: boolean
}

/** Everything, but what needs the user. */
const firstChoice = (r: ImportReport): Choice => ({
  rooms: new Set(r.rooms.map((x) => x.id)),
  integrations: new Set(
    r.integrations
      .filter((i) => importable(i) && i.status !== "reconnect")
      .map((i) => i.id)
  ),
  scenes: new Set(importableScenes(r).map((s) => s.id)),
  automations: new Set(importableAutomations(r).map((a) => a.id)),
  floors: r.floors.length > 1,
})

const toggled = (set: Set<string>, id: string, on: boolean) => {
  const next = new Set(set)
  if (on) next.add(id)
  else next.delete(id)
  return next
}

function ChoiceStep({
  report,
  plan,
  choice,
  setChoice,
}: {
  report: ImportReport
  plan: ReturnType<typeof planRooms>
  choice: Choice
  setChoice: (c: Choice) => void
}) {
  const list = report.integrations.filter(importable)
  const scenes = importableScenes(report)
  const automations = importableAutomations(report)
  const devices = list
    .filter((i) => choice.integrations.has(i.id))
    .reduce((n, i) => n + i.devices, 0)
  const names = new Map(plan.map((p) => [p.id, p]))
  return (
    <div className="flex flex-col gap-4">
      {report.rooms.length > 0 && (
        <Group
          icon={<DoorOpen className="size-4" />}
          title={t("Pièces")}
          detail={tn(choice.rooms.size, "{n} pièce", "{n} pièces")}
          total={report.rooms.length}
          chosen={choice.rooms.size}
          onAll={(on) =>
            setChoice({
              ...choice,
              rooms: new Set(on ? report.rooms.map((r) => r.id) : []),
            })
          }
        >
          {report.floors.length > 1 && (
            <label className="flex cursor-pointer items-center gap-3 border-t border-border/60 py-2.5 pr-4 pl-11 text-sm">
              <span className="flex-1 text-muted-foreground">
                {t("Mettre l'étage devant le nom de la pièce")}
              </span>
              <Switch
                checked={choice.floors}
                onCheckedChange={(floors) => setChoice({ ...choice, floors })}
              />
            </label>
          )}
          {report.rooms.map((r) => (
            <Line
              key={r.id}
              checked={choice.rooms.has(r.id)}
              onChange={(on) =>
                setChoice({ ...choice, rooms: toggled(choice.rooms, r.id, on) })
              }
              title={names.get(r.id)?.name ?? r.name}
              detail={[
                tn(r.devices, "{n} appareil", "{n} appareils"),
                names.get(r.id)?.exists && t("existe déjà, fusionnée"),
              ]
                .filter(Boolean)
                .join(" · ")}
            />
          ))}
        </Group>
      )}
      {list.length > 0 && (
        <Group
          icon={<Puzzle className="size-4" />}
          title={t("Intégrations et leurs appareils")}
          detail={[
            tn(choice.integrations.size, "{n} intégration", "{n} intégrations"),
            tn(devices, "{n} appareil", "{n} appareils"),
          ].join(" · ")}
          total={list.length}
          chosen={choice.integrations.size}
          onAll={(on) =>
            setChoice({
              ...choice,
              integrations: new Set(on ? list.map((i) => i.id) : []),
            })
          }
        >
          {list.map((i) => (
            <Line
              key={i.id}
              checked={choice.integrations.has(i.id)}
              onChange={(on) =>
                setChoice({
                  ...choice,
                  integrations: toggled(choice.integrations, i.id, on),
                })
              }
              title={
                moduleName(i).startsWith(titleOf(i))
                  ? moduleName(i)
                  : `${titleOf(i)} · ${moduleName(i)}`
              }
              detail={[
                i.devices > 0 && tn(i.devices, "{n} appareil", "{n} appareils"),
                i.status === "install" && t("module installé"),
                i.status === "reconnect" &&
                  (i.need === "account"
                    ? t("compte à reconnecter")
                    : i.need === "pair"
                      ? t("à associer")
                      : t("adresse à donner")),
              ]
                .filter(Boolean)
                .join(" · ")}
            />
          ))}
        </Group>
      )}
      {scenes.length > 0 && (
        <Group
          icon={<Clapperboard className="size-4" />}
          title={t("Scènes")}
          detail={[
            tn(choice.scenes.size, "{n} scène", "{n} scènes"),
            t("chacune devient une routine"),
          ].join(" · ")}
          total={scenes.length}
          chosen={choice.scenes.size}
          onAll={(on) =>
            setChoice({
              ...choice,
              scenes: new Set(on ? scenes.map((s) => s.id) : []),
            })
          }
        >
          {scenes.map((s) => (
            <Line
              key={s.id}
              checked={choice.scenes.has(s.id)}
              onChange={(on) =>
                setChoice({
                  ...choice,
                  scenes: toggled(choice.scenes, s.id, on),
                })
              }
              title={s.name}
              detail={
                s.actions < s.entities
                  ? t("{n} actions sur {total}", {
                      n: s.actions,
                      total: s.entities,
                    })
                  : tn(s.actions, "{n} action", "{n} actions")
              }
            />
          ))}
        </Group>
      )}
      {automations.length > 0 && (
        <Group
          icon={<Workflow className="size-4" />}
          title={t("Automatisations")}
          detail={[
            tn(
              choice.automations.size,
              "{n} automatisation",
              "{n} automatisations"
            ),
            t("importées désactivées, à vérifier avant de les activer"),
          ].join(" · ")}
          total={automations.length}
          chosen={choice.automations.size}
          onAll={(on) =>
            setChoice({
              ...choice,
              automations: new Set(on ? automations.map((a) => a.id) : []),
            })
          }
        >
          {automations.map((a) => (
            <Line
              key={a.id}
              checked={choice.automations.has(a.id)}
              onChange={(on) =>
                setChoice({
                  ...choice,
                  automations: toggled(choice.automations, a.id, on),
                })
              }
              title={a.name}
              detail={t("désactivée")}
            />
          ))}
        </Group>
      )}
      <Note>
        {t(
          "Tout s'ajoute à cette maison, sans rien remplacer : un appareil que Breezone pilote déjà n'est pas ajouté une seconde fois."
        )}
      </Note>
    </div>
  )
}

// ---- Import and what is left --------------------------------------------------------------

function Progress({
  done,
  title,
  detail,
}: {
  done: boolean
  title: string
  detail?: string
}) {
  return (
    <li className="flex items-center gap-3 py-2.5 text-sm">
      {done ? (
        <span className="grid size-5.5 flex-none place-items-center rounded-full bg-success text-background">
          <Check className="size-3.5" strokeWidth={3} />
        </span>
      ) : (
        <Loader2 className="size-5.5 flex-none animate-spin text-primary" />
      )}
      <span className="flex-1">{title}</span>
      {detail && (
        <span className="text-xs text-muted-foreground">{detail}</span>
      )}
    </li>
  )
}

function Running({ run }: { run: ImportRun }) {
  const added = run.integrations.done >= run.integrations.total
  const rooms = run.rooms.created + run.rooms.merged
  return (
    <ul className="divide-y divide-border/60">
      <Progress
        done={rooms > 0 || run.integrations.done > 0}
        title={t("Pièces")}
        detail={[
          run.rooms.created > 0 &&
            tn(run.rooms.created, "{n} créée", "{n} créées"),
          run.rooms.merged > 0 &&
            tn(run.rooms.merged, "{n} fusionnée", "{n} fusionnées"),
        ]
          .filter(Boolean)
          .join(" · ")}
      />
      {run.modules.length > 0 && (
        <Progress
          done
          title={t("Modules installés")}
          detail={run.modules.map(brand).join(", ")}
        />
      )}
      <Progress
        done={added}
        title={t("Intégrations ajoutées avec leurs accès")}
        detail={t("{n} sur {total}", {
          n: run.integrations.done,
          total: run.integrations.total,
        })}
      />
      {added && (
        <Progress
          done={false}
          title={t("Appareils rangés dans leurs pièces")}
          detail={t("en attente des appareils qui répondent")}
        />
      )}
      {added && run.pending.length > 0 && (
        <Progress done={false} title={t("Routines et automatisations")} />
      )}
    </ul>
  )
}

type TaskText = {
  icon: ReactNode
  title: string
  detail: string
  action?: { label: string; to: string }
}

const MODULES = "/settings?tab=modules"

function taskText(k: ImportTask): TaskText {
  const name = k.title || (k.module ? brand(k.module) : "")
  const devices =
    k.devices > 0 ? tn(k.devices, "{n} appareil", "{n} appareils") : ""
  const more = (text: string) => [devices, text].filter(Boolean).join(" · ")
  switch (k.kind) {
    case "account":
      return {
        icon: <KeyRound className="size-4" />,
        title: t("Reconnecter {name}", { name }),
        detail: more(
          t("son accès ne se transfère pas : connectez-vous une fois")
        ),
        action: { label: t("Connecter"), to: MODULES },
      }
    case "pair":
      return {
        icon: <KeyRound className="size-4" />,
        title: t("Associer {name}", { name }),
        detail: more(t("à associer une fois avec Breezone")),
        action: { label: t("Associer"), to: MODULES },
      }
    case "address":
      return {
        icon: <Network className="size-4" />,
        title: t("Ajouter {name}", { name }),
        detail: more(
          t("son adresse ne peut pas être reprise : cherchez-le sur le réseau")
        ),
        action: { label: t("Ajouter"), to: MODULES },
      }
    case "module":
      return {
        icon: <Puzzle className="size-4" />,
        title: t("Installer le module de {name}", { name }),
        detail: k.error?.[lang()] ?? devices,
        action: { label: t("Ouvrir"), to: MODULES },
      }
    case "refused":
      return {
        icon: <TriangleAlert className="size-4" />,
        title: t("Ajouter {name} à la main", { name }),
        detail: k.error?.[lang()] ?? devices,
        action: { label: t("Ajouter"), to: MODULES },
      }
    case "zigbee2mqtt":
      return {
        icon: <Radio className="size-4" />,
        title: t("Réseau Zigbee2MQTT"),
        detail: more(
          t(
            "gardez-le sur l'ancienne box en attendant, ou réappairez ses appareils avec le Zigbee de Breezone"
          )
        ),
        action: { label: t("Ouvrir"), to: MODULES },
      }
    case "zha":
      return {
        icon: <Radio className="size-4" />,
        title: tn(
          k.devices,
          "Réappairer {n} appareil Zigbee",
          "Réappairer {n} appareils Zigbee"
        ),
        detail: t("Avec le Zigbee de Breezone"),
        action: { label: t("Ouvrir"), to: MODULES },
      }
    case "zwave_js":
      return {
        icon: <Radio className="size-4" />,
        title: t("Brancher la clé Z-Wave sur la machine de Breezone"),
        detail: more(t("quand vous arrêtez l'ancienne box")),
        action: { label: t("Ouvrir"), to: MODULES },
      }
    case "matter":
      return {
        icon: <Radio className="size-4" />,
        title: tn(
          k.devices,
          "Ajouter {n} appareil Matter",
          "Ajouter {n} appareils Matter"
        ),
        detail: t(
          "Breezone devient une box de plus sur chacun, l'ancienne les garde"
        ),
        action: { label: t("Ajouter"), to: MODULES },
      }
    case "scenes":
      return {
        icon: <Clapperboard className="size-4" />,
        title: tn(
          // An import of before: names only.
          k.notes.length || k.names.length,
          "Revoir {n} scène",
          "Revoir {n} scènes"
        ),
        detail: t("Ce qui n'a pas pu en être repris est à refaire si besoin"),
        action: { label: t("Ouvrir"), to: "/routines" },
      }
    case "automations":
      return {
        icon: <Workflow className="size-4" />,
        title:
          k.names.length > 0
            ? tn(
                k.names.length,
                "Revoir {n} automatisation, puis l'activer",
                "Revoir {n} automatisations, puis les activer"
              )
            : tn(
                k.notes.length,
                "Refaire {n} automatisation",
                "Refaire {n} automatisations"
              ),
        detail:
          k.names.length > 0 && k.notes.length > 0
            ? tn(
                k.notes.length,
                "Et {n} qui n'a pas pu être traduite, à refaire si besoin",
                "Et {n} qui n'ont pas pu être traduites, à refaire si besoin"
              )
            : k.names.length > 0
              ? t("Elles sont arrivées désactivées")
              : t("Pas de traduction possible, à refaire si besoin"),
        action: { label: t("Ouvrir"), to: "/routines" },
      }
  }
}

const isRadio = (kind: ImportTask["kind"]): kind is RadioKind =>
  RADIOS.some((r) => r.id === kind)

function TaskLine({
  k,
  welcome,
  containers,
}: {
  k: ImportTask
  welcome: boolean
  containers: RadioContainers
}) {
  const qc = useQueryClient()
  const tick = useMutation({
    mutationFn: (done: boolean) => importApi.setTask(k.key, done),
    onSuccess: (run) => qc.setQueryData(["import-last"], run),
    onError: (e) => toast.error(errorText(e)),
  })
  const { icon, title, detail, action } = taskText(k)
  return (
    <li className="flex items-start gap-3 py-3.5 text-sm">
      <Checkbox
        className="mt-2.5"
        aria-label={t("Fait : {task}", { task: title })}
        checked={k.done}
        disabled={tick.isPending}
        onCheckedChange={(v) => tick.mutate(v === true)}
      />
      <span
        className={cn(
          "grid size-9 flex-none place-items-center rounded-xl",
          k.done ? "bg-success/15 text-success" : "bg-warning/15 text-warning"
        )}
      >
        {icon}
      </span>
      <div className="min-w-0 flex-1">
        <div
          className={cn(
            "font-medium",
            k.done && "text-muted-foreground line-through"
          )}
        >
          {title}
        </div>
        <div className="text-xs text-muted-foreground first-letter:uppercase">
          {detail}
        </div>
        {isRadio(k.kind) && !k.done && (
          <RadioReadiness kind={k.kind} containers={containers} />
        )}
        {!k.done && <Reasons notes={k.notes} />}
        {k.names.length > 0 && !k.done && (
          <details className="mt-1 text-xs">
            <summary className="cursor-pointer text-primary">
              {t("Voir la liste")}
            </summary>
            <ul className="mt-1 ml-4 list-disc text-muted-foreground">
              {k.names.map((n, i) => (
                <li key={`${i}-${n}`}>{n}</li>
              ))}
            </ul>
          </details>
        )}
      </div>
      {action && !k.done && !welcome && (
        <Button variant="outline" size="sm" asChild>
          <Link to={action.to}>{action.label}</Link>
        </Button>
      )}
    </li>
  )
}

function Done({ run, welcome }: { run: ImportRun; welcome: boolean }) {
  const ticked = run.tasks.filter((k) => k.done).length
  return (
    <div className="flex flex-col gap-6">
      {run.interrupted && (
        <Alert variant="destructive">
          <TriangleAlert />
          <AlertDescription>
            {t(
              "L'import s'est arrêté avant la fin. Ce qui est ajouté reste : relancez-le avec la même sauvegarde pour prendre la suite."
            )}
          </AlertDescription>
        </Alert>
      )}
      <div className="grid grid-cols-[repeat(auto-fit,minmax(8rem,1fr))] gap-2 sm:gap-3">
        <Figure
          value={run.rooms.created + run.rooms.merged}
          label={tn(run.rooms.created + run.rooms.merged, "pièce", "pièces")}
        />
        <Figure
          value={run.devices.found}
          label={tn(run.devices.found, "appareil ajouté", "appareils ajoutés")}
        />
        <Figure
          value={run.devices.placed}
          label={tn(
            run.devices.placed,
            "rangé dans sa pièce",
            "rangés dans leur pièce"
          )}
        />
        {run.routines > 0 && (
          <Figure
            value={run.routines}
            label={tn(run.routines, "routine", "routines")}
          />
        )}
        {run.automations > 0 && (
          <Figure
            value={run.automations}
            label={tn(
              run.automations,
              "automatisation désactivée",
              "automatisations désactivées"
            )}
          />
        )}
      </div>
      {run.already > 0 && (
        <Note>
          {tn(
            run.already,
            "{n} intégration était déjà dans cette maison : elle n'a pas été ajoutée une seconde fois.",
            "{n} intégrations étaient déjà dans cette maison : elles n'ont pas été ajoutées une seconde fois."
          )}
        </Note>
      )}
      {(run.tasks.length + run.silent.length + run.pending.length > 0 ||
        canRequest(run.missing)) && (
        <section>
          <div className="flex items-center justify-between gap-3">
            <h2 className="font-semibold">{t("Ce qu'il reste à faire")}</h2>
            {run.tasks.length > 0 && (
              <Badge variant="outline">
                {t("{n} sur {total}", { n: ticked, total: run.tasks.length })}
              </Badge>
            )}
          </div>
          <ul className="divide-y divide-border/60">
            {run.tasks.map((k) => (
              <TaskLine
                key={k.key}
                k={k}
                welcome={welcome}
                containers={run.containers}
              />
            ))}
            {run.silent.length > 0 && (
              <li className="flex items-start gap-3 py-3.5 text-sm">
                <span className="ml-7 grid size-9 flex-none place-items-center rounded-xl bg-primary/15 text-primary">
                  <Clock className="size-4" />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="font-medium">
                    {tn(
                      run.silent.length,
                      "{n} module n'a pas encore répondu",
                      "{n} modules n'ont pas encore répondu"
                    )}
                  </div>
                  <div className="text-xs text-muted-foreground">
                    {run.silent.join(", ")}
                    {" · "}
                    {t(
                      "leurs appareils iront dans leur pièce dès qu'ils répondent, pendant sept jours"
                    )}
                  </div>
                </div>
                <Badge variant="outline">{t("automatique")}</Badge>
              </li>
            )}
            {run.pending.length > 0 && (
              <li className="flex items-start gap-3 py-3.5 text-sm">
                <span className="ml-7 grid size-9 flex-none place-items-center rounded-xl bg-primary/15 text-primary">
                  <Clock className="size-4" />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="font-medium">
                    {tn(
                      run.pending.length,
                      "{n} scène ou automatisation attend ses appareils",
                      "{n} scènes ou automatisations attendent leurs appareils"
                    )}
                  </div>
                  <div className="text-xs text-muted-foreground">
                    {run.pending.join(", ")}
                    {" · "}
                    {t(
                      "création dès que les appareils sont là, pendant trente jours"
                    )}
                  </div>
                </div>
                <Badge variant="outline">{t("automatique")}</Badge>
              </li>
            )}
            {canRequest(run.missing) && (
              <li className="flex items-start gap-3 py-3.5 text-sm">
                <span className="ml-7 grid size-9 flex-none place-items-center rounded-xl bg-muted text-muted-foreground">
                  <Puzzle className="size-4" />
                </span>
                <div className="min-w-0 flex-1">
                  <div className="font-medium">
                    {tn(
                      run.missing.integrations.length,
                      "{n} intégration pas encore gérée",
                      "{n} intégrations pas encore gérées"
                    )}
                  </div>
                  <div className="text-xs text-muted-foreground">
                    {run.missing.integrations
                      .map((i) => domainName(i.domain))
                      .join(", ")}
                    {" · "}
                    {t("les plus demandées passent en premier")}
                  </div>
                </div>
                <IntegrationRequest
                  missing={run.missing}
                  label={t("Demander")}
                />
              </li>
            )}
          </ul>
          <p className="mt-2 text-xs text-muted-foreground">
            {t("Cette liste reste dans Réglages › Breezone.")}
          </p>
        </section>
      )}
    </div>
  )
}

// ---- Page ---------------------------------------------------------------------------------

/**
 * The import of a home from another box, step by step: the box, its backup, what Breezone can take,
 * the choice, then the import itself, which goes on without the page.
 */
export function ImportPage() {
  const [params, setParams] = useSearchParams()
  const qc = useQueryClient()
  const welcome = params.get("from") === "welcome"
  // Arrived for the last import (from the settings), or just started one.
  const following = params.get("last") !== null
  const admin = currentUser()?.role === "admin"
  const [step, setStep] = useState(welcome ? 1 : 0)
  // From the welcome page, already chosen there.
  const [source, setSource] = useState(() => sourceInfo(params.get("source")))
  const [file, setFile] = useState<File | null>(null)
  const [secret, setSecret] = useState("")
  const [sent, setSent] = useState(0)
  const [report, setReport] = useState<ImportReport | null>(null)
  const [choice, setChoice] = useState<Choice | null>(null)
  const sending = useRef<AbortController | null>(null)

  const last = useQuery({
    queryKey: ["import-last"],
    queryFn: importApi.last,
    enabled: admin,
    refetchInterval: (q) =>
      q.state.data?.running
        ? 1500
        : q.state.data?.silent.length || q.state.data?.pending.length
          ? 15000
          : false,
  })
  const here = useOwnRooms()
  const run = last.data
  const current = following || run?.running ? 4 : step

  const analyze = useMutation({
    mutationFn: async (f: File) => {
      sending.current = new AbortController()
      setSent(0)
      return analyzeBackup(
        source.id,
        f,
        source.key ? secret.trim() : "",
        setSent,
        sending.current.signal
      )
    },
    onSuccess: (r) => {
      setReport(r)
      setChoice(firstChoice(r))
      // Not kept longer than needed.
      setSecret("")
      setStep(2)
    },
  })
  const aborted =
    analyze.error instanceof DOMException && analyze.error.name === "AbortError"

  const plan = useMemo(
    () =>
      report && choice
        ? planRooms(report.rooms, here ?? [], choice.floors)
        : [],
    [report, choice, here]
  )
  const start = useMutation({
    mutationFn: (v: { report: ImportReport; choice: Choice }) =>
      importApi.run(v.report.id, {
        rooms: plan
          .filter((p) => v.choice.rooms.has(p.id))
          .map(({ id, name }) => ({ id, name })),
        integrations: [...v.choice.integrations],
        scenes: [...v.choice.scenes],
        automations: [...v.choice.automations],
      }),
    onSuccess: (r) => {
      qc.setQueryData(["import-last"], r)
      setParams(
        (p) => {
          p.set("last", "1")
          return p
        },
        { replace: true }
      )
    },
    onError: (e) => {
      toast.error(errorText(e))
      // Read too long ago: the backup is to be sent again.
      if (e instanceof ApiError && e.status === 404) {
        setReport(null)
        setStep(1)
      }
    },
  })

  const leave = () => {
    if (report) void importApi.forget(report.id).catch(() => undefined)
  }
  const back = welcome ? "/bienvenue" : "/settings?tab=breezone"

  if (!admin || (following && last.isSuccess && !run)) {
    return (
      <Shell step={0} title={t("Aucun import")} back="/maison">
        <p className="text-sm text-muted-foreground">
          {admin
            ? t("Aucune maison n'a encore été importée ici.")
            : t("Un administrateur peut importer une maison.")}
        </p>
      </Shell>
    )
  }

  if (current === 4) {
    if (!run)
      return <Shell step={4} title={t("Import en cours…")} back={back} />
    return run.running ? (
      <Shell
        step={4}
        title={t("Import en cours…")}
        text={t(
          "Vous pouvez quitter cette page : l'import continue, et le résultat vous attendra dans Réglages › Breezone."
        )}
        actions={
          <Button variant="outline" asChild>
            <Link to={welcome ? "/bienvenue?imported=1" : "/maison"}>
              {t("Continuer en arrière-plan")}
            </Link>
          </Button>
        }
      >
        <Running run={run} />
      </Shell>
    ) : (
      <Shell
        step={run.interrupted ? 4 : 5}
        title={
          run.interrupted
            ? t("Import interrompu")
            : t("Votre maison est arrivée")
        }
        text={t(
          "L'ancienne box continue de fonctionner : arrêtez-la quand tout vous convient ici."
        )}
        actions={
          <Button asChild onClick={() => void qc.invalidateQueries()}>
            <Link to={welcome ? "/bienvenue?imported=1" : "/maison"}>
              {welcome ? t("Continuer") : t("Ouvrir Breezone")}
            </Link>
          </Button>
        }
      >
        <Done run={run} welcome={welcome} />
      </Shell>
    )
  }

  if (current === 0) {
    return (
      <Shell
        step={0}
        title={t("D'où venez-vous ?")}
        text={t("Choisissez la box dont vous reprenez la maison.")}
        actions={
          <Button variant="ghost" asChild>
            <Link to={back}>{t("Annuler")}</Link>
          </Button>
        }
      >
        <ImportSources
          onChoose={(id) => {
            if (id !== source.id) {
              // The file of one box says nothing to another.
              setSource(sourceInfo(id))
              setFile(null)
              setSecret("")
              analyze.reset()
            }
            setStep(1)
          }}
        />
      </Shell>
    )
  }

  if (current === 1 || !report || !choice) {
    if (analyze.isPending && file) {
      return (
        <Shell
          step={1}
          title={t("Lecture de la sauvegarde…")}
          text={t("Gardez cette page ouverte le temps de l'envoi.")}
          actions={
            <Button variant="outline" onClick={() => sending.current?.abort()}>
              {t("Annuler")}
            </Button>
          }
        >
          <Reading file={file} sent={sent} />
        </Shell>
      )
    }
    return (
      <Shell
        step={1}
        title={t("Envoyez votre sauvegarde {box}", { box: source.name })}
        onBack={welcome ? undefined : () => setStep(0)}
        back={welcome ? back : undefined}
        actions={
          <Button disabled={!file} onClick={() => file && analyze.mutate(file)}>
            {t("Analyser")}
          </Button>
        }
      >
        <BackupStep
          source={source}
          file={file}
          setFile={(f) => {
            setFile(f)
            analyze.reset()
          }}
          secret={secret}
          setSecret={setSecret}
          error={aborted ? null : analyze.error}
        />
      </Shell>
    )
  }

  if (current === 2) {
    const { name, version } = report.home
    return (
      <Shell
        step={2}
        title={t("Voici ce que Breezone peut reprendre")}
        text={[
          name &&
            t("Maison « {name} » de {box} {version}.", {
              name,
              box: sourceInfo(report.source).name,
              version: version ?? "",
            }).replace(" .", "."),
          t("Rien n'est encore importé."),
        ]
          .filter(Boolean)
          .join(" ")}
        onBack={() => {
          leave()
          setReport(null)
          setStep(1)
        }}
        actions={
          <Button onClick={() => setStep(3)}>
            {t("Choisir quoi importer")}
          </Button>
        }
      >
        <ReportStep report={report} />
      </Shell>
    )
  }

  const devices = report.integrations
    .filter((i) => choice.integrations.has(i.id))
    .reduce((n, i) => n + i.devices, 0)
  return (
    <Shell
      step={3}
      title={t("Que voulez-vous importer ?")}
      text={t("Tout est coché, sauf ce qui demande une action de votre part.")}
      onBack={() => setStep(2)}
      actions={
        <Button
          disabled={
            start.isPending ||
            !here ||
            choice.rooms.size +
              choice.integrations.size +
              choice.scenes.size +
              choice.automations.size ===
              0
          }
          onClick={() => start.mutate({ report, choice })}
        >
          {start.isPending && <Loader2 className="animate-spin" />}
          {devices > 0
            ? tn(devices, "Importer {n} appareil", "Importer {n} appareils")
            : t("Importer")}
        </Button>
      }
    >
      <ChoiceStep
        report={report}
        plan={plan}
        choice={choice}
        setChoice={setChoice}
      />
    </Shell>
  )
}

function Shell({
  step,
  title,
  text,
  back,
  onBack,
  actions,
  children,
}: {
  step: number
  title: string
  text?: string
  /** Where « Retour » goes, or what it does. */
  back?: string
  onBack?: () => void
  actions?: ReactNode
  children?: ReactNode
}) {
  return (
    <div className="fz-backdrop flex min-h-svh items-center justify-center p-4">
      <div className="grid w-full max-w-5xl overflow-hidden rounded-3xl border border-border/60 bg-card/90 shadow-2xl backdrop-blur-xl md:grid-cols-[240px_1fr]">
        <aside className="hidden flex-col gap-6 border-r bg-sidebar/60 p-6 md:flex">
          <Brand />
          <StepRail steps={STEPS} step={step} />
        </aside>
        <main className="flex min-w-0 flex-col gap-5 p-6 md:p-8">
          <div className="md:hidden">
            <Brand />
          </div>
          <div>
            {/* Beside it, the list of the steps tells it on a wide screen. */}
            {step < STEPS.length && (
              <div className="mb-1.5 text-xs text-muted-foreground first-letter:uppercase md:hidden">
                {t("étape {n} sur {total}", {
                  n: step + 1,
                  total: STEPS.length,
                })}
              </div>
            )}
            <h1 className="font-heading text-2xl font-semibold tracking-tight">
              {title}
            </h1>
            {text && (
              <p className="mt-1 text-sm text-muted-foreground">{text}</p>
            )}
          </div>
          <div className="min-h-48">{children}</div>
          <div className="flex flex-wrap items-center justify-between gap-2 border-t pt-5">
            {back ? (
              <Button variant="ghost" asChild>
                <Link to={back}>{t("Retour")}</Link>
              </Button>
            ) : onBack ? (
              <Button variant="ghost" onClick={onBack}>
                {t("Retour")}
              </Button>
            ) : (
              <span />
            )}
            <div className="flex flex-wrap gap-2">{actions}</div>
          </div>
        </main>
      </div>
    </div>
  )
}
