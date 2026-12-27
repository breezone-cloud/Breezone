import { api, homeImage } from "@/lib/api"
import { appUrl } from "@/lib/base"
import { t } from "@/lib/i18n"
import type { Cut } from "@/lib/plan-image"

/** The image of a plan, or the pages of a PDF, being laid on a floor. */
export type Drawing = {
  file: string
  pages: number
  /** Draws a page, from 0. */
  page: (i: number) => Promise<HTMLCanvasElement>
}

const IMAGES = ["jpg", "jpeg", "png", "webp", "avif", "gif", "bmp", "heic"]
export const IMAGE_ACCEPT = ["pdf", ...IMAGES].map((e) => `.${e}`).join()
export const IMAGE_FORMATS = "PDF, JPG, PNG, WebP"

const MAX_FILE = 100e6
/** To cut a part out of it: a sheet often holds several floors. */
const READ_SIDE = 4000
const KEPT_SIDE = 3000

export class ImageError extends Error {}

const extension = (name: string) =>
  name.slice(name.lastIndexOf(".") + 1).toLowerCase()

export const isImage = (file: File) =>
  file.type.startsWith("image/") ||
  [...IMAGES, "pdf"].includes(extension(file.name))

function blank(w: number, h: number) {
  const canvas = document.createElement("canvas")
  canvas.width = Math.max(1, Math.round(w))
  canvas.height = Math.max(1, Math.round(h))
  const to = canvas.getContext("2d")!
  // A transparent drawing would get a black paper once in JPEG.
  to.fillStyle = "#fff"
  to.fillRect(0, 0, canvas.width, canvas.height)
  return { canvas, to }
}

async function picture(blob: Blob, file: string): Promise<Drawing> {
  let bitmap: ImageBitmap
  try {
    bitmap = await createImageBitmap(blob)
  } catch {
    throw new ImageError(
      t(
        "Ce navigateur ne lit pas cette image. Convertissez-la en JPG ou en PNG."
      )
    )
  }
  const k = Math.min(1, READ_SIDE / Math.max(bitmap.width, bitmap.height))
  const { canvas, to } = blank(bitmap.width * k, bitmap.height * k)
  to.drawImage(bitmap, 0, 0, canvas.width, canvas.height)
  bitmap.close()
  return { file, pages: 1, page: async () => canvas }
}

async function pdf(file: File): Promise<Drawing> {
  // The build for browsers that are not of this year.
  const [{ getDocument, GlobalWorkerOptions }, { default: worker }] =
    await Promise.all([
      import("pdfjs-dist/legacy/build/pdf.mjs"),
      import("pdfjs-dist/legacy/build/pdf.worker.min.mjs?url"),
    ])
  GlobalWorkerOptions.workerSrc = worker
  const decoders = import.meta.env.DEV
    ? "/node_modules/pdfjs-dist/wasm/"
    : appUrl("/pdf/")
  try {
    const doc = await getDocument({
      data: new Uint8Array(await file.arrayBuffer()),
      useWasm: false,
      wasmUrl: new URL(decoders, location.href).href,
    }).promise
    return {
      file: file.name,
      pages: doc.numPages,
      page: async (i) => {
        const page = await doc.getPage(i + 1)
        const { width, height } = page.getViewport({ scale: 1 })
        const viewport = page.getViewport({
          scale: READ_SIDE / Math.max(width, height),
        })
        const { canvas } = blank(viewport.width, viewport.height)
        await page.render({ canvas, viewport }).promise
        return canvas
      },
    }
  } catch (e) {
    throw new ImageError(
      e instanceof Error && e.name === "PasswordException"
        ? t("Ce PDF est protégé par un mot de passe.")
        : t("Ce PDF n’est pas lisible.")
    )
  }
}

export async function readImage(file: File): Promise<Drawing> {
  if (file.size > MAX_FILE) throw new ImageError(t("Fichier trop lourd."))
  return extension(file.name) === "pdf" || file.type === "application/pdf"
    ? pdf(file)
    : picture(file, file.name)
}

/** What is cut out of a page, as it is kept: without what the photo says of its place and date. */
export async function cutOut(from: HTMLCanvasElement, cut: Cut) {
  const k = Math.min(1, KEPT_SIDE / Math.max(cut.w, cut.h))
  const { canvas, to } = blank(cut.w * k, cut.h * k)
  to.imageSmoothingQuality = "high"
  to.drawImage(
    from,
    cut.x,
    cut.y,
    cut.w,
    cut.h,
    0,
    0,
    canvas.width,
    canvas.height
  )
  return jpeg(canvas)
}

export const jpeg = (canvas: HTMLCanvasElement) =>
  new Promise<Blob>((done, fail) =>
    canvas.toBlob(
      (b) =>
        b
          ? done(b)
          : fail(new ImageError(t("L’image n’a pas pu être préparée."))),
      "image/jpeg",
      0.88
    )
  )

// ---------- The images of the floors ----------

const urls = new Map<string, Promise<string | null>>()

/** Where the browser finds the image of a floor; null: it is gone. */
export function imageUrl(id: string) {
  const known = urls.get(id)
  if (known) return known
  const asked = homeImage(id).then((b) => b && URL.createObjectURL(b))
  urls.set(id, asked)
  // Asked again next time.
  asked.catch(() => urls.delete(id))
  return asked
}

export async function sendImage(image: Blob) {
  const { id } = await api.sendHomeImage(image)
  if (!(await urls.get(id)?.catch(() => null)))
    urls.set(id, Promise.resolve(URL.createObjectURL(image)))
  return id
}

/** The image a floor already has, to lay it again; null: it is gone. */
export async function keptImage(id: string) {
  const blob = await homeImage(id)
  return blob && picture(blob, "")
}
