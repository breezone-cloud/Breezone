import * as THREE from "three"
import { toCreasedNormals } from "three/addons/utils/BufferGeometryUtils.js"
import { appUrl } from "@/lib/base"
import { t } from "@/lib/i18n"
import type { Furniture } from "./furniture"

// The furniture and the trees of the kits of Kenney (kenney.nl, CC0), packed by
// `scripts/kenney.mjs` in a single file read when a plan or the catalogue needs it.

type Pack = {
  materials: string[]
  /** By part: its material, its points in millimetres, its triangles. */
  models: Record<string, [number, string, string][]>
}
type Part = { color: string; geometry: THREE.BufferGeometry; glass: boolean }

/** The colours of the kits, as those of the models drawn here: a style knows their matters. */
const COLOR: Record<string, string> = {
  _defaultMat: "#e6eaf6",
  wood: "#b98d62",
  woodDark: "#a37a53",
  woodInner: "#c3a27c",
  woodBark: "#6b4f3a",
  woodBarkDark: "#5b4a3c",
  carpet: "#5d6fa8",
  carpetDarker: "#40549b",
  carpetWhite: "#eef1fb",
  fur: "#c98d6a",
  glass: "#9fc4e6",
  metal: "#c9d0e4",
  metalLight: "#e6eaf6",
  metalMedium: "#8892b0",
  metalDark: "#3c4568",
  plant: "#3b7d5c",
  grass: "#4b9b72",
  leafsGreen: "#3b7d5c",
  leafsDark: "#2f6b52",
  leafsFall: "#c9824a",
  stone: "#7c849b",
  stoneDark: "#59627a",
  dirt: "#8a7357",
  dirtDark: "#6b4f3a",
  colorRed: "#c9584f",
  colorRedDark: "#a2443d",
  colorPurple: "#8a6fc4",
  colorYellow: "#e3b84f",
}

let pack: Pack | null = null
let loading: Promise<void> | null = null
const parts = new Map<string, Part[]>()

/** Reads the kits, once. Without them, their models are left out. */
export function loadKit(): Promise<void> {
  loading ??= fetch(appUrl("/models/kenney.json"))
    .then((r) => (r.ok ? r.json() : Promise.reject(new Error(r.statusText))))
    .then((p: Pack) => {
      pack = p
    })
    .catch(() => {
      loading = null
    })
  return loading
}

export const kitReady = () => pack !== null

const bytes = (text: string) =>
  Uint8Array.from(atob(text), (c) => c.charCodeAt(0)).buffer

function partsOf(name: string): Part[] {
  const known = parts.get(name)
  if (known || !pack) return known ?? []
  const made = (pack.models[name] ?? []).map(([material, points, index]) => {
    const g = new THREE.BufferGeometry()
    const at = Float32Array.from(new Int16Array(bytes(points)), (v) => v / 1000)
    g.setAttribute("position", new THREE.BufferAttribute(at, 3))
    g.setIndex(new THREE.BufferAttribute(new Uint16Array(bytes(index)), 1))
    const word = pack!.materials[material]
    return {
      color: COLOR[word] ?? "#c9d0e4",
      geometry: toCreasedNormals(g, 0.7),
      glass: word === "glass",
    }
  })
  parts.set(name, made)
  return made
}

const KIT = "k-"
/** A model that has to be read first. */
export const fromKit = (kind: string) => kind.startsWith(KIT)

const model = (
  name: string,
  label: string,
  room: Furniture["room"]
): Furniture => ({
  id: KIT + name,
  label,
  room,
  build(p, o) {
    for (const { color, geometry, glass } of partsOf(name)) {
      const m = new THREE.Mesh(
        geometry,
        p.material(
          color,
          glass ? { transparent: true, opacity: 0.35, roughness: 0.1 } : {}
        )
      )
      m.castShadow = !glass
      m.receiveShadow = true
      o.add(m)
    }
  },
})

export const KIT_FURNITURE: Furniture[] = [
  model("loungeSofaCorner", t("Canapé d’angle"), "living"),
  model("loungeSofaLong", t("Canapé méridienne"), "living"),
  model("loungeSofaOttoman", t("Pouf"), "living"),
  model("loungeChairRelax", t("Fauteuil inclinable"), "living"),
  model("tableCoffeeGlass", t("Table basse en verre"), "living"),
  model("tableCoffeeSquare", t("Table basse carrée"), "living"),
  model("sideTable", t("Console"), "living"),
  model("cabinetTelevisionDoors", t("Meuble TV à portes"), "living"),
  model("bookcaseOpen", t("Bibliothèque ouverte"), "living"),
  model("bookcaseClosedWide", t("Grande bibliothèque"), "living"),
  model("bookcaseOpenLow", t("Bibliothèque basse"), "living"),
  model("rugRound", t("Tapis rond"), "living"),
  model("pottedPlant", t("Grande plante"), "living"),
  model("coatRackStanding", t("Portemanteau"), "living"),
  model("tableRound", t("Table ronde"), "kitchen"),
  model("tableCloth", t("Table et nappe"), "kitchen"),
  model("chair", t("Chaise"), "kitchen"),
  model("chairCushion", t("Chaise rembourrée"), "kitchen"),
  model("stoolBar", t("Tabouret de bar"), "kitchen"),
  model("kitchenBar", t("Bar"), "kitchen"),
  model("kitchenCabinet", t("Meuble bas"), "kitchen"),
  model("kitchenCabinetUpper", t("Meuble haut"), "kitchen"),
  model("kitchenCabinetCornerInner", t("Meuble d’angle"), "kitchen"),
  model("kitchenStoveElectric", t("Four et plaque"), "kitchen"),
  model("kitchenFridgeBuiltIn", t("Réfrigérateur encastré"), "kitchen"),
  model("kitchenFridgeSmall", t("Petit réfrigérateur"), "kitchen"),
  model("trashcan", t("Poubelle"), "kitchen"),
  model("bedBunk", t("Lits superposés"), "bedroom"),
  model("cabinetBedDrawer", t("Chevet à tiroir"), "bedroom"),
  model("benchCushionLow", t("Banquette"), "bedroom"),
  model("bathroomCabinet", t("Armoire de toilette"), "bath"),
  model("bathroomSink", t("Lavabo sur pied"), "bath"),
  model("chairDesk", t("Fauteuil de bureau"), "office"),
  model("deskCorner", t("Bureau d’angle"), "office"),
  model("dryer", t("Sèche-linge"), "other"),
  model("washerDryerStacked", t("Lave-linge et sèche-linge"), "other"),
  model("cardboardBoxClosed", t("Carton"), "other"),
  model("tree_default", t("Arbre rond"), "outside"),
  model("tree_oak", t("Chêne"), "outside"),
  model("tree_detailed", t("Arbre touffu"), "outside"),
  model("tree_thin", t("Arbre élancé"), "outside"),
  model("tree_small", t("Petit arbre"), "outside"),
  model("tree_cone", t("Cyprès"), "outside"),
  model("tree_pineRoundA", t("Pin"), "outside"),
  model("tree_pineTallA_detailed", t("Grand sapin"), "outside"),
  model("tree_palm", t("Palmier"), "outside"),
  model("tree_palmDetailedTall", t("Grand palmier"), "outside"),
  model("plant_bushDetailed", t("Buisson touffu"), "outside"),
  model("plant_flatTall", t("Plante à grandes feuilles"), "outside"),
  model("grass_large", t("Herbes hautes"), "outside"),
  model("flower_redA", t("Fleur rouge"), "outside"),
  model("flower_purpleA", t("Fleur violette"), "outside"),
  model("flower_yellowA", t("Fleur jaune"), "outside"),
  model("cactus_tall", t("Cactus"), "outside"),
  model("rock_largeC", t("Rocher herbeux"), "outside"),
  model("stone_largeA", t("Rocher"), "outside"),
  model("stump_round", t("Souche"), "outside"),
  model("log_stack", t("Tas de bois"), "outside"),
  model("campfire_stones", t("Foyer"), "outside"),
  model("fence_simple", t("Clôture"), "outside"),
  model("fence_planks", t("Palissade"), "outside"),
  model("fence_gate", t("Portillon"), "outside"),
  model("pot_large", t("Jardinière"), "outside"),
  model("path_stone", t("Pas japonais"), "outside"),
  model("path_stoneCircle", t("Dalles rondes"), "outside"),
  model("path_wood", t("Allée en bois"), "outside"),
  model("crop_pumpkin", t("Citrouille"), "outside"),
  model("crops_leafsStageB", t("Plant du potager"), "outside"),
  model("tent_detailedClosed", t("Tente"), "outside"),
  model("canoe", t("Canoë"), "outside"),
  model("bridge_wood", t("Passerelle"), "outside"),
]
