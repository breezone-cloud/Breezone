import { Copy } from "lucide-react"
import { toast } from "sonner"
import { t } from "@/lib/i18n"
import { cn } from "@/lib/utils"
import { Button } from "@/components/ui/button"
import { Label } from "@/components/ui/label"

function copy(text: string, done: string) {
  navigator.clipboard.writeText(text).then(() => toast.success(done))
}

/** A block of text to copy as it is (a token, a command). `wrap`: words, not a command. */
export function CopyBlock({
  label,
  text,
  wrap = false,
}: {
  label: string
  text: string
  wrap?: boolean
}) {
  return (
    <div className="grid gap-1.5">
      <Label>{label}</Label>
      <div className="flex gap-2">
        <pre
          className={cn(
            "min-w-0 flex-1 overflow-x-auto rounded-xl border bg-muted/40 px-3 py-2 text-xs",
            wrap ? "font-sans whitespace-pre-wrap" : "font-mono whitespace-pre"
          )}
        >
          {text}
        </pre>
        <Button
          size="icon"
          variant="outline"
          aria-label={t("Copier")}
          onClick={() => copy(text, t("Copié"))}
        >
          <Copy />
        </Button>
      </div>
    </div>
  )
}
