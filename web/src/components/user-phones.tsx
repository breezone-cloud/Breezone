import { useMutation, useQueryClient } from "@tanstack/react-query"
import { ChevronDown, QrCode } from "lucide-react"
import { useState } from "react"
import { toast } from "sonner"
import { Confirm } from "@/components/confirm"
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
import { Switch } from "@/components/ui/switch"
import { api, ApiError, type UserDetails, type UserPhone } from "@/lib/api"
import { errorText, relativeTime } from "@/lib/format"
import { t, tn } from "@/lib/i18n"

/** "2 téléphones · reçoit les notifications", under the name of an account. */
export function phonesSummary(user: UserDetails) {
  if (user.phones.length === 0) return t("aucun téléphone")
  const count = tn(user.phones.length, "{n} téléphone", "{n} téléphones")
  return `${count} · ${
    user.notifications
      ? t("reçoit les notifications")
      : t("ne reçoit pas les notifications")
  }`
}

function phoneState(p: UserPhone) {
  if (p.notifications === null) return t("À activer depuis l'appareil")
  if (!p.notifications) return t("Coupées")
  return p.last_error
    ? t("Le dernier envoi a échoué : {error}", { error: p.last_error })
    : t("Reçues sur cet appareil")
}

const OLD = 30 * 86400

/** Those that no longer show up, most often an app installed again since: set apart. */
export function splitPhones(phones: UserPhone[], now = Date.now() / 1000) {
  const old = (p: UserPhone) => now - p.last_used_at > OLD
  return {
    recent: phones.filter((p) => !old(p)),
    old: phones.filter(old),
  }
}

type PhoneChanges = Parameters<typeof api.setUserPhone>[2]

/** Installs the module that looks for the phones the first time it is needed. */
async function setPhone(
  user: number,
  phone: number,
  changes: PhoneChanges,
  onInstalled: () => unknown
) {
  try {
    return await api.setUserPhone(user, phone, changes)
  } catch (e) {
    if (!(e instanceof ApiError) || e.data.code !== "module") throw e
    await api.installModule("network_presence")
    void onInstalled()
    return await api.setUserPhone(user, phone, changes)
  }
}

/** The phones of an account, and whether the notifications go to it (administrators). */
export function UserPhonesDialog({
  user,
  onConnect,
  onClose,
}: {
  user: UserDetails
  onConnect: () => void
  onClose: () => void
}) {
  const qc = useQueryClient()
  const options = {
    onSuccess: () => qc.invalidateQueries({ queryKey: ["users"] }),
    onError: (e: unknown) => toast.error(errorText(e)),
  }
  const account = useMutation({
    mutationFn: (notifications: boolean) =>
      api.updateUser(user.id, { notifications }),
    ...options,
  })
  const phone = useMutation({
    mutationFn: ({ id, ...changes }: PhoneChanges & { id: number }) =>
      setPhone(user.id, id, changes, () =>
        qc.invalidateQueries({ queryKey: ["modules"] })
      ),
    ...options,
  })
  const remove = useMutation({
    mutationFn: api.revokeSession,
    onSuccess: () => {
      toast.success(t("Téléphone retiré"))
      qc.invalidateQueries({ queryKey: ["users"] })
      qc.invalidateQueries({ queryKey: ["sessions"] })
    },
    onError: options.onError,
  })
  const [showOld, setShowOld] = useState(false)
  const { recent, old } = splitPhones(user.phones)
  const [asked, setAsked] = useState<UserPhone | null>(null)
  if (asked) {
    return (
      <PhonePresenceDialog
        user={user}
        phone={asked}
        onClose={() => setAsked(null)}
      />
    )
  }
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {t("Téléphones de {name}", { name: user.username })}
          </DialogTitle>
          <DialogDescription>
            {t(
              "Un téléphone s'ajoute seul quand on s'y connecte avec l'application."
            )}
          </DialogDescription>
        </DialogHeader>
        <label className="flex items-center gap-3 rounded-2xl border p-4">
          <span className="min-w-0 flex-1">
            <span className="block font-medium">
              {t("Envoyer les notifications à ce compte")}
            </span>
            <span className="block text-sm text-muted-foreground">
              {user.role === "admin"
                ? t("Les messages de l'action « Prévenir ».")
                : t(
                    "Les messages de l'action « Prévenir », seulement pour les automatismes dont ce compte voit tous les appareils."
                  )}
            </span>
          </span>
          <Switch
            checked={user.notifications}
            disabled={account.isPending}
            onCheckedChange={(on) => account.mutate(on)}
          />
        </label>
        {[...recent, ...(showOld ? old : [])].map((p) => (
          <div key={p.id} className="grid gap-3 rounded-2xl border p-4">
            <div className="flex items-start gap-3">
              <div className="min-w-0 flex-1">
                <div className="font-medium">{p.name}</div>
                <div className="text-xs text-muted-foreground">
                  {t("actif {when}", { when: relativeTime(p.last_used_at) })}
                </div>
              </div>
              <Confirm
                title={t("Retirer « {name} » ?", { name: p.name })}
                description={t(
                  "Ce téléphone est déconnecté de Breezone et ne reçoit plus de notifications. Il revient dans la liste si l'on s'y connecte à nouveau."
                )}
                onConfirm={() => remove.mutate(p.id)}
              >
                <Button variant="ghost" size="sm" disabled={remove.isPending}>
                  {t("Retirer")}
                </Button>
              </Confirm>
            </div>
            <label className="flex items-center gap-3">
              <span className="min-w-0 flex-1 text-sm">
                {t("Notifications")}
                <span className="block text-xs text-muted-foreground">
                  {phoneState(p)}
                </span>
              </span>
              <Switch
                checked={p.notifications === true && user.notifications}
                disabled={
                  p.notifications === null ||
                  !user.notifications ||
                  phone.isPending
                }
                onCheckedChange={(on) =>
                  phone.mutate({ id: p.id, notifications: on })
                }
              />
            </label>
            <div className="flex items-center gap-3">
              <span className="min-w-0 flex-1 text-sm">
                {t("Dit si {name} est à la maison", { name: user.username })}
                {p.presence && (
                  <button
                    type="button"
                    className="block text-left text-xs text-muted-foreground underline underline-offset-2"
                    onClick={() => setAsked(p)}
                  >
                    {p.presence.there === null
                      ? t("pas encore de réponse")
                      : p.presence.there
                        ? t("à la maison")
                        : t("absent")}{" "}
                    · {t("Avancé")}
                  </button>
                )}
              </span>
              <Switch
                aria-label={t("Dit si {name} est à la maison", {
                  name: user.username,
                })}
                checked={p.presence !== null}
                disabled={phone.isPending}
                onCheckedChange={(on) =>
                  phone.mutate({ id: p.id, presence: on ? {} : null })
                }
              />
            </div>
          </div>
        ))}
        {old.length > 0 && (
          <Button
            variant="ghost"
            size="sm"
            className="justify-self-start text-muted-foreground"
            aria-expanded={showOld}
            onClick={() => setShowOld(!showOld)}
          >
            <ChevronDown className={showOld ? "rotate-180" : undefined} />
            {showOld
              ? t("Masquer les anciennes connexions")
              : tn(
                  old.length,
                  "{n} connexion inactive depuis plus de 30 jours",
                  "{n} connexions inactives depuis plus de 30 jours"
                )}
          </Button>
        )}
        {user.phones.length > 0 && (
          <p className="text-sm text-muted-foreground">
            {t("Chacun peut changer ces réglages sur son téléphone.")}
          </p>
        )}
        <DialogFooter className="gap-2">
          <Button variant="outline" onClick={onConnect}>
            <QrCode /> {t("QR code de connexion")}
          </Button>
          <Button onClick={onClose}>{t("Fermer")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}

const MINUTES = [5, 10, 15, 30, 60]

/** Where a phone is looked for on the home network, to tell whether its owner is home. */
function PhonePresenceDialog({
  user,
  phone,
  onClose,
}: {
  user: UserDetails
  phone: UserPhone
  onClose: () => void
}) {
  const qc = useQueryClient()
  const [address, setAddress] = useState(
    phone.presence?.address ?? phone.address ?? ""
  )
  const [minutes, setMinutes] = useState(phone.presence?.away_after ?? 10)
  const save = useMutation({
    mutationFn: () =>
      api.setUserPhone(user.id, phone.id, {
        presence: { address: address.trim(), away_after: minutes },
      }),
    onSuccess: async () => {
      await qc.invalidateQueries({ queryKey: ["users"] })
      void qc.invalidateQueries({ queryKey: ["presence"] })
      onClose()
    },
    onError: (e) => toast.error(errorText(e)),
  })
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {t("Présence avec {name}", { name: phone.name })}
          </DialogTitle>
          <DialogDescription>
            {t(
              "L'application dit elle-même quand le téléphone arrive ou part. Entre-temps, Breezone vérifie qu'il répond sur le réseau de la maison."
            )}
          </DialogDescription>
        </DialogHeader>
        <form
          className="grid gap-4"
          onSubmit={(e) => {
            e.preventDefault()
            save.mutate()
          }}
        >
          <div className="grid gap-2">
            <Label htmlFor="phone-address">{t("Adresse du téléphone")}</Label>
            <Input
              id="phone-address"
              value={address}
              placeholder="192.168.1.42"
              onChange={(e) => setAddress(e.target.value)}
            />
            <p className="text-xs text-muted-foreground">
              {t(
                "L'application la donne et la met à jour quand le téléphone est à la maison. À indiquer seulement si elle est vide ou fausse."
              )}
            </p>
          </div>
          <div className="grid gap-2">
            <Label htmlFor="phone-away">{t("Absent après")}</Label>
            <Select
              value={String(minutes)}
              onValueChange={(v) => setMinutes(Number(v))}
            >
              <SelectTrigger id="phone-away" className="w-full">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {[...new Set([...MINUTES, minutes])]
                  .sort((a, b) => a - b)
                  .map((n) => (
                    <SelectItem key={n} value={String(n)}>
                      {t("{n} minutes sans réponse", { n })}
                    </SelectItem>
                  ))}
              </SelectContent>
            </Select>
          </div>
          <p className="text-sm text-muted-foreground">
            {phone.presence?.zone
              ? t(
                  "Cet iPhone prévient quand il quitte la maison : son silence ne suffit pas à le dire absent."
                )
              : t(
                  "{name} est à la maison dès qu'un de ses téléphones choisis y est. Le bouton « Je suis à la maison » reste possible.",
                  { name: user.username }
                )}
          </p>
          <DialogFooter className="gap-2">
            <Button type="button" variant="outline" onClick={onClose}>
              {t("Annuler")}
            </Button>
            <Button type="submit" disabled={save.isPending}>
              {t("Enregistrer")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
