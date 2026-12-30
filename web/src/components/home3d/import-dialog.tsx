import { useRef, useState } from "react"
import { useNavigate } from "react-router"
import { Upload } from "lucide-react"
import { errorText } from "@/lib/format"
import { t } from "@/lib/i18n"
import { groupsOf } from "@/lib/model-import"
import type { ImagePlace } from "@/lib/plan-image"
import { cn } from "@/lib/utils"
import { BrandLoader } from "@/components/brand"
import { Button } from "@/components/ui/button"
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog"
import { openImage } from "./opened-image"
import { openModel, type Destination } from "./opened-model"
import { IMAGE_ACCEPT, IMAGE_FORMATS, isImage, readImage } from "./read-image"
import { ACCEPT, FORMATS, ModelError, readModel } from "./read-model"

const titleOf = (imageOnly: boolean) =>
  imageOnly
    ? t("Déposer une image ou un PDF")
    : t("Déposer un modèle 3D, une image ou un PDF")

/** Where a file is dropped, or chosen: it is read, then sorted or laid on its own page. */
export function DropFile({
  imageOnly = false,
  model,
  image,
  className,
}: {
  /** Not a 3D file. */
  imageOnly?: boolean
  /** Where a 3D file goes. */
  model?: Destination
  /** Where an image goes. */
  image?: ImagePlace
  className?: string
}) {
  const navigate = useNavigate()
  const input = useRef<HTMLInputElement>(null)
  const [over, setOver] = useState(false)
  const [reading, setReading] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const take = async (file: File | undefined) => {
    if (!file || reading) return
    setReading(true)
    setError(null)
    // The page says it reads before the browser is busy with it.
    await new Promise((r) => setTimeout(r, 50))
    try {
      if (imageOnly || isImage(file)) {
        openImage({ drawing: await readImage(file), to: image })
        return navigate("/maison-3d/caler")
      }
      const groups = groupsOf(await readModel(file))
      if (!groups.length)
        throw new ModelError(t("Ce fichier ne contient pas de modèle 3D."))
      openModel({ file: file.name, groups, to: model })
      navigate("/maison-3d/importer")
    } catch (e) {
      setError(errorText(e))
      setReading(false)
    }
  }
  return (
    <div
      className={cn(
        "grid justify-items-center gap-2 rounded-2xl border border-dashed px-6 py-8 text-center",
        over && "border-primary bg-primary/5",
        className
      )}
      onDragOver={(e) => {
        e.preventDefault()
        setOver(true)
      }}
      onDragLeave={() => setOver(false)}
      onDrop={(e) => {
        e.preventDefault()
        setOver(false)
        void take(e.dataTransfer.files[0])
      }}
    >
      {reading ? (
        <BrandLoader label={t("Lecture du fichier…")} className="py-2" />
      ) : (
        <>
          <Upload className="size-7" aria-hidden />
          <b className="text-sm font-semibold">{titleOf(imageOnly)}</b>
        </>
      )}
      {!imageOnly && <p className="text-xs text-muted-foreground">{FORMATS}</p>}
      <p className="text-xs text-muted-foreground">{IMAGE_FORMATS}</p>
      <Button
        variant="outline"
        disabled={reading}
        onClick={() => input.current?.click()}
      >
        {t("Parcourir")}
      </Button>
      <input
        ref={input}
        type="file"
        accept={imageOnly ? IMAGE_ACCEPT : `${ACCEPT},${IMAGE_ACCEPT}`}
        className="hidden"
        aria-label={t("Fichier")}
        onChange={(e) => {
          void take(e.target.files?.[0])
          e.target.value = ""
        }}
      />
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      {!imageOnly && (
        <p className="text-xs text-muted-foreground">
          {t(
            "Toute la maison ou un seul étage. Depuis SketchUp, exportez en KMZ."
          )}
        </p>
      )}
    </div>
  )
}

export function ImportDialog({
  imageOnly = false,
  title = t("Importer"),
  model,
  image,
  onClose,
}: {
  imageOnly?: boolean
  title?: string
  model?: Destination
  image?: ImagePlace
  onClose: () => void
}) {
  return (
    <Dialog open onOpenChange={(o) => !o && onClose()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{title}</DialogTitle>
          <DialogDescription className="sr-only">
            {titleOf(imageOnly)}
          </DialogDescription>
        </DialogHeader>
        <DropFile imageOnly={imageOnly} model={model} image={image} />
      </DialogContent>
    </Dialog>
  )
}
