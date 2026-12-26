import { useEffect, useRef, useState, type FormEvent } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Loader2, Plus, Save } from "lucide-react"
import { toast } from "sonner"
import { api, type DriverInfo, type SourceView } from "@/lib/api"
import { ADD_PRODUCT, type Adding } from "@/lib/adding"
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
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"

type Field = DriverInfo["config"][number]

/** The fields of a driver beyond its address, typed by hand (credentials, keys, panels…). */
export function extraFields(info: DriverInfo | undefined): Field[] {
  return (info?.config ?? []).filter(
    (f) => f.name !== "host" && f.name !== "device_id"
  )
}

export function useDrivers() {
  return useQuery({
    queryKey: ["drivers"],
    queryFn: api.drivers,
    staleTime: Infinity,
  })
}

/** The values typed, as the server reads them: numbers as numbers, blanks left out. */
function configOf(fields: Field[], values: Record<string, string>) {
  const config: Record<string, unknown> = {}
  for (const f of fields) {
    const v = (values[f.name] ?? "").trim()
    if (!v) continue
    config[f.name] =
      f.type === "number" || f.type === "integer"
        ? Number(v.replace(",", "."))
        : v
  }
  return config
}

function missing(fields: Field[], values: Record<string, string>) {
  return fields.some(
    (f) =>
      !f.optional && f.type !== "password" && !(values[f.name] ?? "").trim()
  )
}

/** A field with a few values: a list. One set otherwise before stays offered. */
export function ChoiceField({
  id,
  choices,
  value,
  onChange,
}: {
  id: string
  choices: NonNullable<Field["choices"]>
  value: string
  onChange: (value: string) => void
}) {
  const known = choices.some((c) => String(c.value) === value)
  return (
    <Select value={value || String(choices[0].value)} onValueChange={onChange}>
      <SelectTrigger id={id} className="w-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {value && !known && <SelectItem value={value}>{value}</SelectItem>}
        {choices.map((c) => (
          <SelectItem key={c.value} value={String(c.value)}>
            {c.label}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  )
}

function Fields({
  fields,
  values,
  onChange,
  keptSecrets,
  id,
}: {
  fields: Field[]
  values: Record<string, string>
  onChange: (name: string, value: string) => void
  /** Editing: a password left blank stays as it is. */
  keptSecrets?: boolean
  id: string
}) {
  const helps = fields.filter((f) => f.help)
  return (
    <div className="grid gap-3">
      <div className="grid gap-3 sm:grid-cols-2">
        {fields.map((f) => (
          // Bottom-aligned: a label on two lines does not push its field below its neighbour's.
          <div
            key={f.name}
            className={cn(
              "grid content-end gap-1.5",
              f.lines && "sm:col-span-full"
            )}
          >
            <Label htmlFor={`${id}-${f.name}`}>{f.label}</Label>
            {f.choices?.length ? (
              <ChoiceField
                id={`${id}-${f.name}`}
                choices={f.choices}
                value={values[f.name] ?? ""}
                onChange={(v) => onChange(f.name, v)}
              />
            ) : f.lines ? (
              <textarea
                id={`${id}-${f.name}`}
                className="min-h-28 rounded-xl border bg-transparent px-3 py-2 text-sm outline-none focus-visible:ring-2 focus-visible:ring-ring"
                spellCheck={false}
                value={values[f.name] ?? ""}
                placeholder={f.optional ? t("facultatif") : undefined}
                onChange={(e) => onChange(f.name, e.target.value)}
              />
            ) : (
              <Input
                id={`${id}-${f.name}`}
                type={f.type === "password" ? "password" : "text"}
                inputMode={
                  f.type === "number"
                    ? "decimal"
                    : f.type === "integer"
                      ? "numeric"
                      : undefined
                }
                autoComplete={f.type === "password" ? "new-password" : "off"}
                value={values[f.name] ?? ""}
                placeholder={
                  f.type === "password" && keptSecrets
                    ? t("inchangé")
                    : f.optional
                      ? t("facultatif")
                      : undefined
                }
                onChange={(e) => onChange(f.name, e.target.value)}
              />
            )}
          </div>
        ))}
      </div>
      {/* Under the fields, not each under its own: the fields of a row stay aligned. */}
      {helps.map((f) => (
        <p key={f.name} className="text-xs text-muted-foreground">
          {helps.length > 1 && (
            <span className="font-medium text-foreground">{f.label} — </span>
          )}
          {f.help}
        </p>
      ))}
    </div>
  )
}

/** Adding a module whose driver asks more than its address. */
export function AddWithConfig({
  info,
  name,
  host,
  deviceId,
  mac,
  note,
  plain,
  onDone,
  onCancel,
}: {
  info: DriverInfo
  name: string
  host?: string
  deviceId?: string | null
  /** The MAC the scan found, for a module that asks for it (a Tydom). */
  mac?: string | null
  note?: string | null
  /** Alone on its page: without a frame, a title nor a way to cancel. */
  plain?: boolean
  onDone: (s: SourceView) => void
  onCancel?: () => void
}) {
  const [values, setValues] = useState<Record<string, string>>(() => ({
    ...(host ? { host } : {}),
    ...(mac && info.config.some((f) => f.name === "mac") ? { mac } : {}),
  }))
  const fields = info.config.filter(
    (f) => f.name !== "device_id" && !THREAD_FIELDS.includes(f.name)
  )
  const add = useMutation({
    mutationKey: ADD_PRODUCT,
    mutationFn: (p: Adding) =>
      api.createSource({
        driver: p.driver,
        // A module whose form asks a name (one source per camera) is named by it.
        name: values.name?.trim() || name,
        config: {
          ...configOf(fields, values),
          ...(p.device_id ? { device_id: p.device_id } : {}),
        },
      }),
    onSuccess: onDone,
    // Said in the form; once it is closed, only a message can tell it.
    onError: (e) => {
      if (!open.current) toast.error(errorText(e))
    },
  })
  const open = useRef(false)
  useEffect(() => {
    open.current = true
    return () => {
      open.current = false
    }
  }, [])
  const submit = (e: FormEvent) => {
    e.preventDefault()
    add.mutate({ driver: info.id, host, device_id: deviceId })
  }
  return (
    <form
      className={cn(
        "grid gap-3",
        !plain && "rounded-2xl border border-primary/40 bg-primary/5 p-3"
      )}
      onSubmit={submit}
    >
      {!plain && (
        <div className="text-sm font-medium">
          {t("Ajouter « {name} »", { name })}
        </div>
      )}
      {note && <p className="text-xs text-muted-foreground">{note}</p>}
      <Fields
        id="add"
        fields={fields}
        values={values}
        onChange={(k, v) => setValues((o) => ({ ...o, [k]: v }))}
      />
      {add.isError && (
        <p role="alert" className="text-sm text-destructive">
          {errorText(add.error)}
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        <Button
          type="submit"
          disabled={add.isPending || missing(fields, values)}
        >
          {add.isPending ? <Loader2 className="animate-spin" /> : <Plus />}
          {t("Ajouter")}
        </Button>
        {onCancel && (
          <Button type="button" variant="ghost" onClick={onCancel}>
            {t("Annuler")}
          </Button>
        )}
      </div>
    </form>
  )
}

/** The settings of a module that puts new devices on a Thread network: chosen on its Thread card. */
const THREAD_FIELDS = ["thread_border_router", "thread_network"]

/** Settings › Modules › a module: what was typed when it was added, to change. */
export function ModuleSettingsCard({ source }: { source: SourceView }) {
  const qc = useQueryClient()
  const drivers = useDrivers()
  const info = drivers.data?.find((d) => d.id === source.driver)
  const fields = extraFields(info)
  const initial = () =>
    Object.fromEntries(
      fields
        .filter((f) => f.type !== "password")
        .map((f) => [
          f.name,
          source.config[f.name] == null ? "" : String(source.config[f.name]),
        ])
    )
  const [values, setValues] = useState<Record<string, string> | null>(null)
  const shown = values ?? initial()
  const save = useMutation({
    mutationFn: () =>
      api.updateSource(source.id, {
        driver: source.driver,
        // A module whose form asks a name (one source per camera) is named by it.
        name: shown.name?.trim() || source.name,
        enabled: source.enabled,
        config: {
          ...Object.fromEntries(
            Object.entries(source.config).filter(
              ([k]) => !fields.some((f) => f.name === k)
            )
          ),
          ...configOf(fields, shown),
        },
      }),
    onSuccess: () => {
      toast.success(t("Réglages enregistrés"))
      setValues(null)
      qc.invalidateQueries({ queryKey: ["sources"] })
      qc.invalidateQueries({ queryKey: ["ui-pages"] })
      qc.invalidateQueries({ queryKey: ["devices"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  if (!fields.some((f) => !THREAD_FIELDS.includes(f.name))) return null
  return (
    <Card className="rounded-3xl">
      <CardHeader>
        <CardTitle>{t("Réglages")}</CardTitle>
        <CardDescription>
          {t(
            "Les mots de passe et clés restent chiffrés sur le serveur : laissés vides, ils ne changent pas."
          )}
        </CardDescription>
      </CardHeader>
      <CardContent>
        <form
          className="grid gap-3"
          onSubmit={(e) => {
            e.preventDefault()
            save.mutate()
          }}
        >
          <Fields
            id={`source-${source.id}`}
            fields={fields.filter((f) => !THREAD_FIELDS.includes(f.name))}
            values={shown}
            keptSecrets
            onChange={(k, v) => setValues({ ...shown, [k]: v })}
          />
          <div>
            <Button
              type="submit"
              variant="outline"
              disabled={!values || save.isPending || missing(fields, shown)}
            >
              {save.isPending ? <Loader2 className="animate-spin" /> : <Save />}
              {t("Enregistrer")}
            </Button>
          </div>
        </form>
      </CardContent>
    </Card>
  )
}
