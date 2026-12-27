import * as THREE from "three"
import { t } from "@/lib/i18n"
import { IMAGE_FORMATS } from "./read-image"

// Reads the 3D files people have, in the browser. Nothing they refer to is fetched: only what came
// in the same file is found.

/** What is read, by extension. A ZIP holds one of them with its textures. */
const MODELS = "glb gltf dae obj fbx 3ds stl 3mf usdz".split(" ")
export const ACCEPT = ["kmz", "zip", ...MODELS].map((e) => `.${e}`).join()
export const FORMATS = "KMZ, GLB, DAE, OBJ, FBX, 3DS, USDZ, 3MF, STL"

const MAX_FILE = 300e6
/** Once unzipped: more is not a home. */
const MAX_UNZIPPED = 600e6

const extension = (name: string) =>
  name.slice(name.lastIndexOf(".") + 1).toLowerCase()
const base = (path: string) =>
  decodeURIComponent(path.split(/[?#]/)[0]).split(/[\\/]/).pop()!.toLowerCase()

export class ModelError extends Error {}

type Files = Map<string, Uint8Array<ArrayBuffer>>

async function unzip(data: Uint8Array<ArrayBuffer>): Promise<Files> {
  const { unzipSync } = await import("three/addons/libs/fflate.module.js")
  let size = 0
  const found = unzipSync(data, {
    filter: (f) => {
      size += f.originalSize
      if (size > MAX_UNZIPPED) throw new ModelError(t("Fichier trop lourd."))
      return !f.name.endsWith("/") && !f.name.startsWith("__MACOSX")
    },
  })
  return new Map(
    Object.entries(found).map(([k, v]) => [k, v as Uint8Array<ArrayBuffer>])
  )
}

/** Finds the textures among the files, by their name, and nowhere else. */
function closedManager(files: Files) {
  const urls: string[] = []
  const manager = new THREE.LoadingManager()
  const link = (data: BlobPart) => {
    const made = URL.createObjectURL(new Blob([data]))
    urls.push(made)
    return made
  }
  manager.setURLModifier((url) => {
    if (url.startsWith("blob:")) return url
    // The page may only read its own server and what it made itself.
    const written = /^data:[^,]*;base64,(.*)$/s.exec(url)
    if (written)
      return link(Uint8Array.from(atob(written[1]), (c) => c.charCodeAt(0)))
    const wanted = base(url)
    for (const [name, data] of files)
      if (base(name) === wanted) return link(data)
    return link("")
  })
  let pending = false
  let done = () => {}
  const loaded = new Promise<void>((resolve) => (done = resolve))
  manager.onStart = () => (pending = true)
  manager.onLoad = done
  return {
    manager,
    /** The textures are read: the model can be copied. */
    settle: async () => {
      if (pending)
        await Promise.race([loaded, new Promise((r) => setTimeout(r, 20_000))])
      for (const u of urls) URL.revokeObjectURL(u)
    },
  }
}

const words = (d: Uint8Array) => new TextDecoder().decode(d)

async function parse(
  name: string,
  data: Uint8Array<ArrayBuffer>,
  files: Files,
  manager: THREE.LoadingManager
): Promise<THREE.Object3D> {
  const buffer = data.buffer.slice(
    data.byteOffset,
    data.byteOffset + data.byteLength
  )
  switch (extension(name)) {
    case "glb":
    case "gltf": {
      const { GLTFLoader } = await import("three/addons/loaders/GLTFLoader.js")
      return (await new GLTFLoader(manager).parseAsync(buffer, "")).scene
    }
    case "dae": {
      const { ColladaLoader } =
        await import("three/addons/loaders/ColladaLoader.js")
      const read = new ColladaLoader(manager).parse(words(data), "")
      if (!read) throw new Error("empty")
      return read.scene
    }
    case "obj": {
      const { OBJLoader } = await import("three/addons/loaders/OBJLoader.js")
      const loader = new OBJLoader(manager)
      const mtl = [...files].find(([n]) => extension(n) === "mtl")
      if (mtl) {
        const { MTLLoader } = await import("three/addons/loaders/MTLLoader.js")
        const materials = new MTLLoader(manager).parse(words(mtl[1]), "")
        materials.preload()
        loader.setMaterials(materials)
      }
      return loader.parse(words(data))
    }
    case "fbx": {
      const { FBXLoader } = await import("three/addons/loaders/FBXLoader.js")
      return new FBXLoader(manager).parse(buffer, "")
    }
    case "3ds": {
      const { TDSLoader } = await import("three/addons/loaders/TDSLoader.js")
      return new TDSLoader(manager).parse(buffer, "")
    }
    case "3mf": {
      const { ThreeMFLoader } =
        await import("three/addons/loaders/3MFLoader.js")
      return new ThreeMFLoader(manager).parse(buffer)
    }
    case "usdz": {
      const { USDLoader } = await import("three/addons/loaders/USDLoader.js")
      return new USDLoader(manager).parse(buffer)
    }
    default: {
      const { STLLoader } = await import("three/addons/loaders/STLLoader.js")
      return new THREE.Mesh(new STLLoader(manager).parse(buffer))
    }
  }
}

/** Those whose vertical is Z, where the file does not say it. */
const Z_UP = ["3ds", "stl", "3mf"]

/** The model of a file, its height along Y; its unit is the one of the file. */
export async function readModel(file: File): Promise<THREE.Object3D> {
  const kind = extension(file.name)
  if (!["kmz", "zip", ...MODELS].includes(kind))
    throw new ModelError(
      t("Format non pris en charge. Formats lus : {formats}.", {
        formats: `${FORMATS}, ${IMAGE_FORMATS}`,
      })
    )
  if (file.size > MAX_FILE) throw new ModelError(t("Fichier trop lourd."))
  const data = new Uint8Array(await file.arrayBuffer())
  try {
    const packed = kind === "kmz" || kind === "zip"
    const files: Files = packed ? await unzip(data) : new Map()
    const found = packed
      ? [...files]
          .filter(([n]) => MODELS.includes(extension(n)))
          .sort((a, b) => b[1].length - a[1].length)[0]
      : ([file.name, data] as const)
    if (!found)
      throw new ModelError(t("Ce fichier ne contient pas de modèle 3D."))
    const { manager, settle } = closedManager(files)
    const model = await parse(found[0], found[1], files, manager)
    await settle()
    const top = new THREE.Group()
    top.add(model)
    if (Z_UP.includes(extension(found[0]))) top.rotation.x = -Math.PI / 2
    top.updateMatrixWorld(true)
    return top
  } catch (e) {
    if (e instanceof ModelError) throw e
    console.warn("3D file", e)
    throw new ModelError(
      t("Ce fichier n’a pas pu être lu. Essayez un export en GLB ou en KMZ.")
    )
  }
}
