import { useRef, useState } from "react"
import { Copy, Mail } from "lucide-react"
import { toast } from "sonner"
import type { ImportMissing } from "@/lib/import-home"
import { t } from "@/lib/i18n"
import {
  REQUESTS_TO,
  isShortened,
  requestLink,
  requestSubject,
  requestText,
} from "@/lib/integration-request"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"

export const canRequest = (m: ImportMissing) =>
  REQUESTS_TO !== "" && m.integrations.length > 0

/** The button, then the message as it will leave: opened in the mail program, or copied. */
export function IntegrationRequest({
  missing,
  label,
}: {
  missing: ImportMissing
  label: string
}) {
  const [open, setOpen] = useState(false)
  const area = useRef<HTMLTextAreaElement>(null)
  const text = [
    `${t("À")} : ${REQUESTS_TO}`,
    `${t("Objet")} : ${requestSubject(missing)}`,
    "",
    requestText(missing),
  ].join("\n")
  const copy = async () => {
    // On a home network without HTTPS, browsers only have the older way.
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      area.current?.select()
      if (!document.execCommand("copy")) return
    }
    toast.success(t("Message copié"))
  }
  return (
    <>
      <Button variant="outline" size="sm" onClick={() => setOpen(true)}>
        {label}
      </Button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>{t("Demander des intégrations")}</DialogTitle>
            <DialogDescription>
              {t(
                "Votre messagerie s'ouvre avec ce message. Rien ne part sans vous, et vous pouvez le modifier avant."
              )}
            </DialogDescription>
          </DialogHeader>
          <textarea
            ref={area}
            readOnly
            value={text}
            rows={Math.min(16, text.split("\n").length + 2)}
            aria-label={t("Message")}
            className="w-full resize-none rounded-2xl border bg-muted/40 p-3.5 font-mono text-xs outline-none focus-visible:ring-3 focus-visible:ring-ring/50"
          />
          <p className="text-xs text-muted-foreground">
            {t(
              "Seulement des marques, des modèles, des versions et des nombres : ni nom de pièce ou d'appareil, ni adresse, ni identifiant."
            )}
          </p>
          {isShortened(missing, REQUESTS_TO) && (
            <p className="text-xs text-muted-foreground">
              {t(
                "Ce message est long : votre messagerie en ouvre une version raccourcie. Pour tout envoyer, copiez-le."
              )}
            </p>
          )}
          <DialogFooter>
            <Button variant="outline" onClick={() => void copy()}>
              <Copy /> {t("Copier le message")}
            </Button>
            <Button asChild>
              <a href={requestLink(missing, REQUESTS_TO)}>
                <Mail /> {t("Ouvrir ma messagerie")}
              </a>
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  )
}
