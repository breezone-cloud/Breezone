import { t } from "@/lib/i18n"

export type StyleId = "soft" | "real" | "photo" | "model" | "drawing" | "wire"

/** What a colour of the models stands for: a style gives each matter its own colour. */
export type Matter =
  | "wall"
  | "slab"
  | "roof"
  | "grass"
  | "leaf"
  | "wood"
  | "dark"
  | "planks"
  | "deck"
  | "tile"
  | "concrete"
  | "path"
  | "fabric"
  | "rug"
  | "leather"
  | "chair"
  | "linen"
  | "stone"
  | "door"
  | "white"

const matters = (matter: Matter, ...colors: string[]) =>
  colors.map((c): [string, Matter] => [c, matter])

export const MATTER: ReadonlyMap<string, Matter> = new Map([
  ...matters("wall", "#dfe4f3", "#b9c2dc"),
  ...matters("slab", "#39456f"),
  ...matters("roof", "#46527c", "#58658f"),
  ...matters("grass", "#3f7a5c"),
  ...matters("leaf", "#2f6b4c", "#3b7d5c", "#2f6b52", "#4b9b72"),
  ...matters("wood", "#b98d62", "#a37a53", "#a97e55", "#c3a27c"),
  ...matters("dark", "#5b4a3c", "#6b4f3a"),
  ...matters("planks", "#9a7350"),
  ...matters("deck", "#8a7357"),
  ...matters("tile", "#8d95a8"),
  ...matters("concrete", "#59627a"),
  ...matters("path", "#7c849b"),
  ...matters("fabric", "#5d6fa8", "#6d7fb8"),
  ...matters("rug", "#40549b"),
  ...matters("leather", "#c98d6a", "#d59c7a"),
  ...matters("chair", "#7f8dbd"),
  ...matters("linen", "#c98d9a"),
  ...matters("stone", "#3c4568"),
  ...matters("door", "#4f6fae"),
  ...matters(
    "white",
    "#eef1fb",
    "#e6eaf6",
    "#dfe5f2",
    "#cfd6ea",
    "#e9edf8",
    "#c9d0e4"
  ),
])

export type Light = {
  sky: number
  sun: number
  exposure: number
  skyColor: string
  groundColor: string
  sunColor: string
  /** How much the lamps glow on the floors and walls. */
  glow: number
  reflections: number
}

const light = (
  sky: number,
  sun: number,
  exposure: number,
  skyColor: string,
  groundColor: string,
  sunColor: string,
  glow: number,
  reflections = 0
): Light => ({
  sky,
  sun,
  exposure,
  skyColor,
  groundColor,
  sunColor,
  glow,
  reflections,
})

export type Style = {
  id: StyleId
  label: string
  day: Light
  night: Light
  palette?: Record<Matter, string>
  /** Without tone mapping: the colours as they are. */
  flat?: boolean
  /** Real matters, drawn on the surfaces, and the lamps lighting them. */
  lush?: boolean
  /** The picture gets finer while the view stays still: sky and lamps by day, then by night. */
  still?: {
    sky: [number, number]
    lamp: [number, number]
    warm?: [number, number]
  }
  /** How far the colours without a matter turn grey. */
  grey?: number
  /** Drawn in lines: the paper and the ink, by day then by night. */
  wire?: { fill: [string, string]; line: [string, string] }
}

export const STYLES: Style[] = [
  {
    id: "soft",
    label: t("Doux"),
    day: light(2.2, 2.6, 0.95, "#ffffff", "#9aa6cc", "#fff1d8", 0.2),
    night: light(0.7, 0.55, 1.05, "#b4c0e4", "#30385a", "#bccaf5", 0.55),
  },
  {
    id: "real",
    label: t("Réaliste"),
    lush: true,
    day: light(0.75, 3.1, 0.82, "#dfeaff", "#b9a98f", "#ffe6c2", 0.12, 0.55),
    night: light(0.3, 0.4, 1.1, "#8093c8", "#3a3a4c", "#9db4ff", 0.34, 0.1),
    palette: {
      wall: "#f1ebe1",
      slab: "#8f897f",
      roof: "#a2583f",
      grass: "#6f8c49",
      leaf: "#557d3c",
      wood: "#b0804f",
      dark: "#5f422d",
      planks: "#b58452",
      deck: "#98704a",
      tile: "#cdc7bc",
      concrete: "#96938e",
      path: "#bfb4a1",
      fabric: "#737d88",
      rug: "#8c5547",
      leather: "#a9683a",
      chair: "#7f897c",
      linen: "#b98b80",
      stone: "#343436",
      door: "#4d5f57",
      white: "#f2f0ec",
    },
  },
  {
    id: "photo",
    label: t("Photo"),
    lush: true,
    still: { sky: [2.7, 0.5], lamp: [2.2, 7], warm: [0.05, 0.16] },
    day: light(0.42, 3.3, 0.72, "#e6eefc", "#b8a78f", "#ffe9cc", 0, 0.4),
    night: light(0.09, 0.24, 1.1, "#8ea2d8", "#3a3632", "#a9bcff", 0, 0.05),
    palette: {
      wall: "#ebe7df",
      slab: "#77736b",
      roof: "#43474c",
      grass: "#5f7044",
      leaf: "#4a6238",
      wood: "#8f6a48",
      dark: "#3f3028",
      planks: "#a98763",
      deck: "#7d624a",
      tile: "#b3aea5",
      concrete: "#85827d",
      path: "#a49d91",
      fabric: "#8d8982",
      rug: "#c4bbad",
      leather: "#75503a",
      chair: "#4a4d50",
      linen: "#9b958c",
      stone: "#2a2b2d",
      door: "#3a3f42",
      white: "#e6e3dc",
    },
  },
  {
    id: "model",
    label: t("Maquette"),
    still: { sky: [2.5, 0.35], lamp: [2, 5] },
    grey: 0.85,
    day: light(0.5, 2.7, 0.72, "#f2f5ff", "#cfc6b8", "#fff3e2", 0),
    night: light(0.08, 0.14, 1.05, "#d8dcec", "#3c3834", "#dfe5ff", 0.03),
    palette: {
      wall: "#f7f5f1",
      slab: "#c9c5bc",
      roof: "#e6e2da",
      grass: "#cbc9bf",
      leaf: "#b3bda5",
      wood: "#dcc09a",
      dark: "#b89a74",
      planks: "#e6dccb",
      deck: "#d9c7ab",
      tile: "#e8e6e1",
      concrete: "#d6d3cc",
      path: "#efede8",
      fabric: "#e3dfd7",
      rug: "#d3cdc1",
      leather: "#dcd3c5",
      chair: "#dcd8d0",
      linen: "#e3ddd3",
      stone: "#b9b5ad",
      door: "#dcc09a",
      white: "#f4f2ee",
    },
  },
  {
    id: "drawing",
    label: t("Dessin"),
    flat: true,
    day: light(1.35, 1.75, 1, "#ffffff", "#cfc4b4", "#ffffff", 0.06),
    night: light(0.75, 0.55, 1, "#7f90d8", "#2c3260", "#a9b6f5", 0.45),
    palette: {
      wall: "#fff8ea",
      slab: "#4a5578",
      roof: "#e2603f",
      grass: "#9ccf63",
      leaf: "#4c9c55",
      wood: "#e2a050",
      dark: "#94613a",
      planks: "#f2ca8a",
      deck: "#dba468",
      tile: "#dcebf2",
      concrete: "#c3c9d6",
      path: "#eadfc4",
      fabric: "#4b86cc",
      rug: "#efb640",
      leather: "#e27455",
      chair: "#6fb596",
      linen: "#f0a3a3",
      stone: "#3c405e",
      door: "#3f7fc0",
      white: "#ffffff",
    },
  },
  {
    id: "wire",
    label: t("Filaire"),
    flat: true,
    day: light(3.14, 0, 1, "#ffffff", "#ffffff", "#ffffff", 0.22),
    night: light(3.14, 0, 1, "#ffffff", "#ffffff", "#ffffff", 0.5),
    wire: { fill: ["#f7faff", "#0c2348"], line: ["#2f5fb8", "#79b4ff"] },
  },
]

export const styleOf = (id: string | null | undefined): Style =>
  STYLES.find((s) => s.id === id) ?? STYLES.find((s) => s.id === "real")!

const KEY = "home3d-style"

/** The style this browser shows the home with. */
export function storedStyle(): StyleId {
  try {
    return styleOf(localStorage.getItem(KEY)).id
  } catch {
    return "real"
  }
}

export function storeStyle(id: StyleId) {
  try {
    localStorage.setItem(KEY, id)
  } catch {
    // Private browsing: the style lasts for the page.
  }
}
