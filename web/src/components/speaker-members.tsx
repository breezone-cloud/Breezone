import { useState } from "react"
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query"
import { Link2, Loader2, Speaker, Unlink } from "lucide-react"
import { toast } from "sonner"
import type { DeviceView } from "@/lib/api"
import { api } from "@/lib/api"
import { errorText } from "@/lib/format"
import { lang, t } from "@/lib/i18n"
import { traitOf } from "@/lib/generic-device"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { Input } from "@/components/ui/input"
import { Label } from "@/components/ui/label"
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select"

const TRAIT = "media.player"

const ROLE_LABEL: Record<string, string> = {
  main: t("Principale"),
  left: t("Gauche"),
  right: t("Droite"),
  left_rear: t("Arrière gauche"),
  right_rear: t("Arrière droite"),
  sub: t("Caisson de basses"),
}

const list = (v: unknown): string[] =>
  Array.isArray(v) ? v.map((x) => (typeof x === "string" ? x : "")) : []

/** The speakers a room of speakers is made of (a home cinema, a stereo pair), as in the app of
 *  the brand: a surround leaves it to be a room of its own, a speaker alone joins another. */
export function SpeakerMembers({
  device,
  devices,
}: {
  device: DeviceView
  devices: DeviceView[]
}) {
  const qc = useQueryClient()
  const catalog = useQuery({ queryKey: ["traits"], queryFn: api.traits })
  const own = device.traits.find((x) => x.split("@")[0] === TRAIT)
  const trait = own ? traitOf(catalog.data, own) : undefined
  const s = (device.state ?? {}) as Record<string, unknown>
  const ids = list(s.member_ids)
  const models = list(s.members)
  const roles = list(s.member_roles)
  const addresses = list(s.member_addresses)
  const [leaving, setLeaving] = useState<number | null>(null)
  const [name, setName] = useState("")
  const [joining, setJoining] = useState(false)
  const [target, setTarget] = useState("")
  const [role, setRole] = useState("")
  const act = useMutation({
    mutationFn: (p: { action: string; params: Record<string, unknown> }) =>
      api.act(device.id, TRAIT, p.action, p.params),
    onSuccess: async (_, p) => {
      setLeaving(null)
      setJoining(false)
      toast.success(
        p.action === "separate"
          ? t("Enceinte séparée : elle apparaît comme un appareil à part")
          : t("Enceinte rattachée")
      )
      // The speakers change their rooms: read again at once, not at the next reading.
      if (device.source_id !== null)
        await api.refreshSource(device.source_id).catch(() => undefined)
      qc.invalidateQueries({ queryKey: ["devices"] })
      qc.invalidateQueries({ queryKey: ["sources"] })
    },
    onError: (e) => toast.error(errorText(e)),
  })
  const separate = trait?.actions.find((a) => a.name === "separate")
  const attach = trait?.actions.find((a) => a.name === "attach")
  if (!trait || ids.length === 0) return null
  // The other rooms of the same household, a speaker alone may join.
  const others = devices.filter(
    (x) =>
      x.id !== device.id &&
      x.source_id === device.source_id &&
      typeof x.reference === "string" &&
      x.traits.some((tr) => tr.split("@")[0] === TRAIT)
  )
  const roleParam = attach?.params.find((p) => p.name === "role")
  const leavingName =
    leaving !== null ? models[leaving] || t("Enceinte") : undefined
  return (
    <div className="grid gap-1.5 pt-2">
      <span className="text-xs text-muted-foreground">
        {ids.length > 1
          ? t("Enceintes de cette pièce")
          : t("Une seule enceinte")}
      </span>
      {ids.map((id, i) => (
        <div
          key={id}
          className="flex flex-wrap items-center gap-2 rounded-xl bg-muted/60 px-3 py-1.5 text-sm"
        >
          <Speaker className="size-4 text-muted-foreground" />
          <span className="font-medium">{models[i] || t("Enceinte")}</span>
          <span className="text-muted-foreground">
            {ROLE_LABEL[roles[i]] ?? roles[i]}
          </span>
          {addresses[i] && (
            <span className="tabular font-mono text-xs text-muted-foreground">
              {addresses[i]}
            </span>
          )}
          {separate && i > 0 && (
            <Button
              variant="ghost"
              size="sm"
              className="ml-auto h-7"
              onClick={() => {
                setName("")
                setLeaving(i)
              }}
            >
              <Unlink /> {t("Séparer")}
            </Button>
          )}
        </div>
      ))}
      {attach && ids.length === 1 && others.length > 0 && (
        <div>
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              setTarget("")
              setRole("")
              setJoining(true)
            }}
          >
            <Link2 /> {t("Rattacher à une autre pièce")}
          </Button>
        </div>
      )}
      <Dialog
        open={leaving !== null}
        onOpenChange={(o) => !o && setLeaving(null)}
      >
        <DialogContent className="sm:max-w-md">
          <form
            className="grid gap-4"
            onSubmit={(e) => {
              e.preventDefault()
              if (leaving === null) return
              act.mutate({
                action: "separate",
                params: {
                  member: ids[leaving],
                  ...(name.trim() ? { name: name.trim() } : {}),
                },
              })
            }}
          >
            <DialogHeader>
              <DialogTitle>
                {t("Séparer « {speaker} » de « {room} » ?", {
                  speaker: leavingName ?? "",
                  room: device.name,
                })}
              </DialogTitle>
              <DialogDescription>
                {t(
                  "Elle devient une pièce à part dans l'application de la marque, et un appareil de Breezone que vous placez dans la pièce de votre choix. « {room} » joue aussitôt sans elle.",
                  { room: device.name }
                )}
              </DialogDescription>
            </DialogHeader>
            <div className="grid gap-1.5">
              <Label htmlFor="member-name">{t("Nom de sa pièce")}</Label>
              <Input
                id="member-name"
                value={name}
                placeholder={t("Bureau, Chambre…")}
                onChange={(e) => setName(e.target.value)}
                autoComplete="off"
              />
            </div>
            <DialogFooter>
              <Button
                type="button"
                variant="outline"
                onClick={() => setLeaving(null)}
              >
                {t("Annuler")}
              </Button>
              <Button type="submit" disabled={act.isPending}>
                {act.isPending && <Loader2 className="animate-spin" />}
                {t("Séparer")}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
      <Dialog open={joining} onOpenChange={setJoining}>
        <DialogContent className="sm:max-w-md">
          <form
            className="grid gap-4"
            onSubmit={(e) => {
              e.preventDefault()
              if (!target || !role) return
              act.mutate({
                action: "attach",
                params: { speaker: target, role },
              })
            }}
          >
            <DialogHeader>
              <DialogTitle>
                {t("Rattacher « {name} »", { name: device.name })}
              </DialogTitle>
              <DialogDescription>
                {t(
                  "Elle joue alors avec cette pièce, comme une de ses enceintes arrière, son caisson ou la droite d'une paire stéréo, et n'est plus un appareil à part."
                )}
              </DialogDescription>
            </DialogHeader>
            <div className="grid gap-1.5">
              <Label>{t("Pièce à rejoindre")}</Label>
              <Select value={target} onValueChange={setTarget}>
                <SelectTrigger aria-label={t("Pièce à rejoindre")}>
                  <SelectValue placeholder={t("Choisir")} />
                </SelectTrigger>
                <SelectContent>
                  {others.map((x) => (
                    <SelectItem key={x.id} value={x.reference as string}>
                      {x.name}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <div className="grid gap-1.5">
              <Label>{t("Rôle")}</Label>
              <Select value={role} onValueChange={setRole}>
                <SelectTrigger aria-label={t("Rôle")}>
                  <SelectValue placeholder={t("Choisir")} />
                </SelectTrigger>
                <SelectContent>
                  {(roleParam?.values ?? []).map((v) => (
                    <SelectItem key={v} value={v}>
                      {roleParam?.value_labels?.[v]?.[lang()] ?? v}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
            <DialogFooter>
              <Button
                type="button"
                variant="outline"
                onClick={() => setJoining(false)}
              >
                {t("Annuler")}
              </Button>
              <Button
                type="submit"
                disabled={!target || !role || act.isPending}
              >
                {act.isPending && <Loader2 className="animate-spin" />}
                {t("Rattacher")}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  )
}
