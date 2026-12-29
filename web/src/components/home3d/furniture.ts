import * as THREE from "three"
import { t } from "@/lib/i18n"
import { KIT_FURNITURE } from "./kit"
import type { Paint } from "./paint"

type Room =
  "living" | "kitchen" | "bedroom" | "bath" | "office" | "outside" | "other"

export const FURNITURE_ROOMS: { id: Room; label: string }[] = [
  { id: "living", label: t("Salon") },
  { id: "kitchen", label: t("Cuisine") },
  { id: "bedroom", label: t("Chambre") },
  { id: "bath", label: t("Bain") },
  { id: "office", label: t("Bureau") },
  { id: "outside", label: t("Extérieur") },
  { id: "other", label: t("Autre") },
]

export type Furniture = {
  id: string
  label: string
  room: Room
  build: (p: Paint, o: THREE.Group) => void
  /** In the photo, when it has more details. */
  fine?: (p: Paint, o: THREE.Group) => void
}

const WOOD = "#b98d62"
const OAK = "#a37a53"
const DARK = "#5b4a3c"
const WHITE = "#eef1fb"
const FABRIC = "#5d6fa8"
const LEATHER = "#c98d6a"
const LINEN = "#c98d9a"
const LEAF = "#3b7d5c"
const GLASS = { transparent: true, opacity: 0.3, roughness: 0.1 }
const SIDES = [-1, 1]

const feet = (p: Paint, o: THREE.Group, x: number, z: number) => {
  for (const i of SIDES)
    for (const j of SIDES)
      p.cylinder(o, [0.02, 0.015, 0.12], [i * x, 0, j * z], "#3c4568")
}

const plainBed = (double: boolean) => (p: Paint, o: THREE.Group) => {
  const w = double ? 1.7 : 1
  p.box(o, [w, 0.35, 2.1], [0, 0, 0.05], OAK)
  p.box(o, [w - 0.08, 0.2, 1.95], [0, 0.33, 0.1], "#e9edf8")
  p.box(o, [w - 0.06, 0.1, 1.3], [0, 0.5, 0.45], double ? "#6d7fb8" : LINEN)
  p.box(o, [w + 0.1, 1, 0.1], [0, 0, -1], OAK)
  for (const x of double ? [-0.4, 0.4] : [0])
    p.box(o, [0.7, 0.14, 0.4], [x, 0.52, -0.65], "#ffffff")
}

const fineBed = (double: boolean) => (p: Paint, o: THREE.Group) => {
  const w = double ? 1.65 : 0.95
  p.cushion(o, [w + 0.1, 0.2, 2.08], [0, 0.1, 0.05], DARK, 0.02)
  p.cushion(o, [w, 0.24, 2], [0, 0.28, 0.05], WHITE, 0.08)
  p.cushion(o, [w + 0.12, 0.17, 1.42], [0, 0.45, 0.37], LINEN, 0.075)
  p.cushion(o, [w + 0.1, 0.1, 0.5], [0, 0.57, 0.73], FABRIC, 0.045)
  p.cushion(o, [w + 0.14, 1, 0.1], [0, 0.08, -1], FABRIC, 0.045)
  for (const x of double ? [-0.41, 0.41] : [0])
    p.cushion(
      o,
      [double ? 0.7 : 0.62, 0.17, 0.42],
      [x, 0.52, -0.67],
      WHITE,
      0.08,
      -0.18
    )
}

const PAINT = "#4a68b8"
const TYRE = "#1b1d24"

/** A side view, front on the right, made this wide. */
function slab(
  p: Paint,
  o: THREE.Group,
  shape: THREE.Shape,
  wide: number,
  color: string,
  options = {}
) {
  const g = new THREE.ExtrudeGeometry(shape, {
    depth: wide - 0.08,
    bevelSize: 0.04,
    bevelThickness: 0.04,
    bevelSegments: 3,
    curveSegments: 20,
  })
  g.translate(0, 0, 0.04 - wide / 2).rotateY(-Math.PI / 2)
  const m = new THREE.Mesh(g, p.material(color, options))
  m.castShadow = m.receiveShadow = true
  o.add(m)
}

/** 4.2 m long, its front ahead. */
/** Solar panels side by side, around the middle of what holds them. */
export function solarPanels(
  p: Paint,
  o: THREE.Group,
  columns: number,
  rows: number
) {
  const lines = { roughness: 0.4 }
  for (let i = 0; i < columns; i++)
    for (let j = 0; j < rows; j++) {
      const x = (i - (columns - 1) / 2) * 1.12
      const z = (j - (rows - 1) / 2) * 1.8
      p.box(o, [1.06, 0.05, 1.72], [x, 0, z], "#18233f", {
        roughness: 0.25,
        metalness: 0.3,
      })
      for (const k of [-0.265, 0, 0.265])
        p.box(o, [0.012, 0.008, 1.66], [x + k, 0.047, z], "#4a5d8c", lines)
      for (const k of [-0.43, 0, 0.43])
        p.box(o, [1, 0.008, 0.012], [x, 0.047, z + k], "#4a5d8c", lines)
    }
}

/** The battery of the home; what shows its charge, from its bottom. */
export function homeBattery(p: Paint, o: THREE.Group) {
  p.box(o, [0.72, 1, 0.26], [0, 0, 0], WHITE, { roughness: 0.4 })
  p.box(o, [0.05, 0.76, 0.02], [0.24, 0.12, 0.13], "#2a3358")
  return p.box(o, [0.05, 0.76, 0.02], [0.24, 0.12, 0.135], "#5be08a", {
    emissive: new THREE.Color("#5be08a"),
    emissiveIntensity: 0.7,
  })
}

/** The electricity meter, its back to the wall. */
export function powerMeter(p: Paint, o: THREE.Group) {
  p.box(o, [0.5, 0.7, 0.16], [0, 1.05, 0], WHITE)
  p.box(o, [0.26, 0.14, 0.02], [0, 1.45, 0.08], "#2a3358", { roughness: 0.2 })
  p.box(o, [0.06, 0.06, 0.02], [0, 1.27, 0.08], "#5be08a")
}

function car(p: Paint, o: THREE.Group) {
  const shiny = { roughness: 0.28, metalness: 0.25 }
  const wheels = [-1.28, 1.3]
  const body = new THREE.Shape()
  body.moveTo(-2.02, 0.32)
  for (const z of wheels) {
    body.lineTo(z - 0.38, 0.24)
    body.absarc(z, 0.33, 0.38, Math.PI, 0, true)
    body.lineTo(z + 0.38, 0.24)
  }
  body.lineTo(2.02, 0.3)
  body.quadraticCurveTo(2.1, 0.55, 1.98, 0.68)
  body.quadraticCurveTo(1.6, 0.86, 0.95, 0.9)
  body.lineTo(-1.9, 0.94)
  body.quadraticCurveTo(-2.1, 0.8, -2.02, 0.32)
  slab(p, o, body, 1.78, PAINT, shiny)
  const cabin = new THREE.Shape()
  cabin.moveTo(1, 0.88)
  cabin.quadraticCurveTo(0.45, 1.3, 0.2, 1.4)
  cabin.lineTo(-1.15, 1.4)
  cabin.quadraticCurveTo(-1.6, 1.25, -1.85, 0.9)
  slab(p, o, cabin, 1.52, "#1a2130", { roughness: 0.12, metalness: 0.2 })
  const roof = new THREE.Shape()
  roof.moveTo(0.3, 1.38)
  roof.quadraticCurveTo(-0.45, 1.5, -1.3, 1.38)
  slab(p, o, roof, 1.5, PAINT, shiny)
  for (const x of SIDES) {
    // Between the two doors.
    p.box(o, [0.03, 0.46, 0.08], [x * 0.765, 0.92, -0.42], PAINT, shiny)
    p.box(o, [0.16, 0.1, 0.1], [x * 0.92, 0.92, 0.62], PAINT, shiny)
    p.box(o, [0.42, 0.09, 0.05], [x * 0.6, 0.62, 2.03], WHITE, {
      roughness: 0.15,
    })
    p.box(o, [0.42, 0.09, 0.05], [x * 0.6, 0.72, -2.05], "#c9584f", {
      roughness: 0.15,
    })
    for (const z of wheels) {
      const wheel = (r: number, thick: number, out: number, color: string) => {
        const m = p.cylinder(o, [r, r, thick], [0, 0, 0], color)
        m.rotation.z = Math.PI / 2
        m.position.set(x * out, 0.33, z)
      }
      wheel(0.33, 0.2, 0.78, TYRE)
      wheel(0.21, 0.02, 0.89, "#c9d0e4")
      wheel(0.06, 0.03, 0.9, TYRE)
    }
  }
}

const list: Furniture[] = [
  {
    id: "sofa",
    label: t("Canapé"),
    room: "living",
    build(p, o) {
      p.box(o, [2.3, 0.42, 0.95], [0, 0, 0], FABRIC)
      p.box(o, [2.3, 0.8, 0.24], [0, 0, -0.38], "#6d7fb8")
      for (const x of SIDES)
        p.box(o, [0.24, 0.6, 0.95], [x * 1.1, 0, 0], "#6d7fb8")
    },
    fine(p, o) {
      feet(p, o, 1.05, 0.36)
      p.cushion(o, [2.2, 0.16, 0.88], [0, 0.12, 0], FABRIC, 0.04)
      p.cushion(o, [2.2, 0.58, 0.2], [0, 0.16, -0.36], FABRIC, 0.08)
      for (const x of SIDES) {
        p.cushion(o, [0.18, 0.46, 0.92], [x * 1.08, 0.12, 0], FABRIC, 0.07)
        p.cushion(o, [0.98, 0.19, 0.7], [x * 0.5, 0.27, 0.07], FABRIC, 0.07)
        p.cushion(
          o,
          [0.94, 0.42, 0.19],
          [x * 0.5, 0.43, -0.2],
          FABRIC,
          0.085,
          -0.16
        )
      }
      p.cushion(
        o,
        [0.42, 0.4, 0.14],
        [0.76, 0.44, 0],
        LEATHER,
        0.07,
        -0.3,
        -0.25
      )
      p.cushion(
        o,
        [0.38, 0.36, 0.13],
        [-0.78, 0.44, 0],
        "#40549b",
        0.065,
        -0.3,
        0.2
      )
    },
  },
  {
    id: "armchair",
    label: t("Fauteuil"),
    room: "living",
    build(p, o) {
      p.box(o, [0.9, 0.4, 0.85], [0, 0, 0], LEATHER)
      p.box(o, [0.9, 0.85, 0.2], [0, 0, -0.33], "#d59c7a")
      for (const x of SIDES)
        p.box(o, [0.18, 0.58, 0.85], [x * 0.36, 0, 0], "#d59c7a")
    },
    fine(p, o) {
      feet(p, o, 0.36, 0.33)
      p.cushion(o, [0.84, 0.16, 0.8], [0, 0.12, 0], LEATHER, 0.04)
      for (const x of SIDES)
        p.cushion(o, [0.14, 0.44, 0.82], [x * 0.38, 0.12, 0], LEATHER)
      p.cushion(o, [0.84, 0.68, 0.17], [0, 0.14, -0.33], LEATHER, 0.08, -0.1)
      p.cushion(o, [0.6, 0.18, 0.62], [0, 0.27, 0.06], LEATHER, 0.07)
    },
  },
  {
    id: "coffee_table",
    label: t("Table basse"),
    room: "living",
    build(p, o) {
      p.box(o, [1.1, 0.06, 0.6], [0, 0.34, 0], WOOD)
      p.box(o, [0.9, 0.34, 0.06], [0, 0, 0], DARK)
    },
  },
  {
    id: "tv_unit",
    label: t("Meuble TV"),
    room: "living",
    build: (p, o) => void p.box(o, [2.1, 0.45, 0.4], [0, 0, 0], WOOD),
  },
  {
    id: "rug",
    label: t("Tapis"),
    room: "living",
    build: (p, o) => void p.box(o, [3, 0.02, 2], [0, 0.01, 0], "#40549b"),
  },
  {
    id: "plant",
    label: t("Plante"),
    room: "living",
    build(p, o) {
      p.cylinder(o, [0.16, 0.12, 0.3], [0, 0, 0], "#c9d0e4")
      p.ball(o, 0.34, [0, 0.66, 0], "#4b9b72")
    },
    fine(p, o) {
      p.cylinder(o, [0.17, 0.12, 0.34], [0, 0, 0], "#3c4568")
      p.cylinder(o, [0.012, 0.016, 0.4], [0, 0.3, 0], "#6b4f3a")
      p.foliage(o, 0.33, [0, 0.82, 0], 150, 0.15)
    },
  },
  {
    id: "stove_base",
    label: t("Caisson"),
    room: "living",
    build(p, o) {
      const steel = "#26272a"
      p.box(o, [0.78, 0.03, 0.49], [0, 0, 0], steel)
      p.box(o, [0.82, 0.012, 0.53], [0, 0.03, 0], steel)
      p.box(o, [0.82, 0.012, 0.53], [0, 0.394, 0], steel)
      p.box(o, [0.82, 0.376, 0.012], [0, 0.03, -0.259], steel)
      for (const x of SIDES)
        p.box(o, [0.012, 0.376, 0.53], [x * 0.406, 0.03, 0], steel)
    },
  },
  {
    id: "dining",
    label: t("Table et chaises"),
    room: "kitchen",
    build(p, o) {
      p.box(o, [1.6, 0.06, 0.85], [0, 0.7, 0], WOOD)
      for (const i of SIDES) {
        p.box(o, [0.1, 0.7, 0.1], [i * 0.6, 0, 0], DARK)
        for (const j of SIDES) {
          const [x, z] = [i * 0.4, j * 0.65]
          p.box(o, [0.4, 0.05, 0.4], [x, 0.42, z], "#7f8dbd")
          p.box(o, [0.05, 0.42, 0.05], [x, 0, z], "#4a5270")
          p.box(o, [0.4, 0.42, 0.05], [x, 0.46, z + j * 0.18], "#7f8dbd")
        }
      }
    },
  },
  {
    id: "counter",
    label: t("Plan de travail"),
    room: "kitchen",
    build(p, o) {
      p.box(o, [2.8, 0.88, 0.6], [0, 0, 0], "#e6eaf6")
      p.box(o, [2.8, 0.05, 0.64], [0, 0.88, 0], "#3c4568")
      p.box(o, [0.6, 0.015, 0.5], [-0.5, 0.935, 0], "#11162b")
    },
  },
  {
    id: "counter_tall",
    label: t("Plan et colonne"),
    room: "kitchen",
    build(p, o) {
      p.box(o, [2.2, 0.88, 0.6], [-0.35, 0, 0], "#e6eaf6")
      p.box(o, [2.2, 0.05, 0.64], [-0.35, 0.88, 0], "#3c4568")
      p.box(o, [0.7, 1.95, 0.62], [1.1, 0, 0], "#cfd6ea")
    },
  },
  {
    id: "fridge",
    label: t("Réfrigérateur"),
    room: "kitchen",
    build(p, o) {
      p.box(o, [0.65, 1.85, 0.65], [0, 0, 0], "#dfe5f2")
      p.box(o, [0.64, 0.015, 0.02], [0, 1.15, 0.325], "#8892b0")
      p.box(o, [0.03, 0.5, 0.04], [-0.26, 1.22, 0.34], "#8892b0")
      p.box(o, [0.03, 0.6, 0.04], [-0.26, 0.45, 0.34], "#8892b0")
    },
  },
  {
    id: "cooker",
    label: t("Cuisinière"),
    room: "kitchen",
    build(p, o) {
      p.box(o, [0.6, 0.88, 0.6], [0, 0, 0], "#dfe5f2")
      p.box(o, [0.6, 0.03, 0.6], [0, 0.88, 0], "#11162b")
      p.box(o, [0.48, 0.4, 0.02], [0, 0.2, 0.3], "#1a2140")
    },
  },
  {
    id: "sink",
    label: t("Évier"),
    room: "kitchen",
    build(p, o) {
      p.box(o, [1, 0.88, 0.6], [0, 0, 0], "#e6eaf6")
      p.box(o, [1, 0.05, 0.64], [0, 0.88, 0], "#3c4568")
      p.box(o, [0.5, 0.015, 0.4], [0, 0.925, 0.02], "#aab4cc")
      p.cylinder(o, [0.02, 0.02, 0.28], [0, 0.93, -0.22], "#c9d0e4")
    },
  },
  {
    id: "bed",
    label: t("Lit double"),
    room: "bedroom",
    build: plainBed(true),
    fine: fineBed(true),
  },
  {
    id: "bed_single",
    label: t("Lit simple"),
    room: "bedroom",
    build: plainBed(false),
    fine: fineBed(false),
  },
  {
    id: "wardrobe",
    label: t("Armoire"),
    room: "bedroom",
    build: (p, o) => void p.box(o, [1.6, 2, 0.6], [0, 0, 0], "#cfd6ea"),
  },
  {
    id: "dresser",
    label: t("Commode"),
    room: "bedroom",
    build(p, o) {
      p.box(o, [1.1, 0.85, 0.48], [0, 0, 0], OAK)
      for (const y of [0.08, 0.34, 0.6])
        p.box(o, [1, 0.2, 0.02], [0, y, 0.24], WOOD)
    },
  },
  {
    id: "nightstand",
    label: t("Table de chevet"),
    room: "bedroom",
    build: (p, o) => void p.box(o, [0.45, 0.45, 0.4], [0, 0, 0], WOOD),
  },
  {
    id: "bath",
    label: t("Baignoire"),
    room: "bath",
    build(p, o) {
      p.box(o, [1.7, 0.55, 0.75], [0, 0, 0], WHITE)
      p.box(o, [1.45, 0.04, 0.52], [0, 0.54, 0], "#7fb8e6")
    },
  },
  {
    id: "shower",
    label: t("Douche"),
    room: "bath",
    build(p, o) {
      p.box(o, [0.95, 0.08, 0.95], [0, 0, 0], WHITE)
      p.box(o, [0.03, 1.95, 0.95], [0.46, 0.08, 0], "#9fc4e6", GLASS)
      p.cylinder(o, [0.015, 0.015, 1.9], [0, 0.08, -0.42], "#c9d0e4")
      p.cylinder(o, [0.13, 0.13, 0.03], [0, 1.95, -0.32], "#c9d0e4")
    },
  },
  {
    id: "basin",
    label: t("Lavabo"),
    room: "bath",
    build(p, o) {
      p.box(o, [0.9, 0.78, 0.48], [0, 0, 0], WOOD)
      p.box(o, [0.94, 0.08, 0.5], [0, 0.78, 0], WHITE)
      p.box(o, [0.9, 0.8, 0.03], [0, 1.1, -0.23], "#a9c3e6", {
        roughness: 0.1,
        metalness: 0.4,
      })
    },
  },
  {
    id: "toilet",
    label: t("Toilettes"),
    room: "bath",
    build(p, o) {
      p.box(o, [0.38, 0.4, 0.52], [0, 0, 0.12], WHITE)
      p.box(o, [0.42, 0.8, 0.18], [0, 0, -0.24], WHITE)
    },
  },
  {
    id: "desk",
    label: t("Bureau"),
    room: "office",
    build(p, o) {
      p.box(o, [1.6, 0.05, 0.7], [0, 0.7, 0], WOOD)
      for (const x of SIDES) p.box(o, [0.05, 0.7, 0.6], [x * 0.75, 0, 0], DARK)
      p.box(o, [0.7, 0.42, 0.03], [0.2, 0.8, -0.15], "#1a2140")
      p.box(o, [0.45, 0.5, 0.45], [0, 0, 0.75], "#7f8dbd")
    },
  },
  {
    id: "shelf",
    label: t("Étagère"),
    room: "office",
    build(p, o) {
      p.box(o, [1.4, 1.7, 0.32], [0, 0, 0], OAK)
      p.box(o, [1.25, 0.3, 0.34], [0, 0.35, 0.01], FABRIC)
      p.box(o, [1.25, 0.3, 0.34], [0, 0.95, 0.01], LEATHER)
    },
  },
  {
    id: "tree",
    label: t("Arbre"),
    room: "outside",
    build(p, o) {
      p.cylinder(o, [0.1, 0.14, 0.9], [0, 0, 0], "#6b4f3a")
      if (p.style.lush)
        for (const [r, x, y, z] of [
          [0.8, 0, 1.75, 0],
          [0.6, 0.55, 1.4, 0.2],
          [0.6, -0.5, 1.45, 0.3],
          [0.6, 0.05, 1.4, -0.55],
          [0.55, 0.1, 2.35, 0.1],
        ])
          p.ball(o, r, [x, y, z], LEAF)
      else {
        p.ball(o, 0.95, [0, 1.4, 0], LEAF)
        p.ball(o, 0.7, [0, 2.2, 0], LEAF)
      }
    },
    fine(p, o) {
      p.cylinder(o, [0.07, 0.13, 1.3], [0, 0, 0], "#6b4f3a")
      for (const [r, x, y, z] of [
        [0.75, 0, 1.95, 0],
        [0.58, 0.5, 1.55, 0.2],
        [0.58, -0.48, 1.6, 0.28],
        [0.56, 0.05, 1.55, -0.5],
        [0.5, 0.1, 2.5, 0.05],
      ])
        p.foliage(o, r, [x, y, z], 420, 0.11)
    },
  },
  {
    id: "fir",
    label: t("Sapin"),
    room: "outside",
    build(p, o) {
      p.cylinder(o, [0.1, 0.13, 0.5], [0, 0, 0], "#6b4f3a")
      for (const [y, r, h] of [
        [0.4, 1, 1.2],
        [1.2, 0.78, 1.1],
        [1.95, 0.52, 1],
      ])
        p.cylinder(o, [0, r, h], [0, y, 0], "#2f6b52", { flatShading: true })
    },
    fine(p, o) {
      p.cylinder(o, [0.06, 0.12, 2.6], [0, 0, 0], "#6b4f3a")
      for (let i = 0; i < 9; i++)
        p.foliage(
          o,
          0.95 - i * 0.1,
          [0, 0.5 + i * 0.29, 0],
          240 - i * 18,
          0.1,
          0.16
        )
    },
  },
  {
    id: "bush",
    label: t("Buisson"),
    room: "outside",
    build: (p, o) => void p.ball(o, 0.5, [0, 0.3, 0], LEAF),
    fine: (p, o) => p.foliage(o, 0.48, [0, 0.3, 0], 480, 0.085),
  },
  {
    id: "hedge",
    label: t("Haie"),
    room: "outside",
    build: (p, o) => void p.box(o, [2.4, 1.1, 0.55], [0, 0, 0], "#2f6b4c"),
  },
  {
    id: "flowers",
    label: t("Fleurs"),
    room: "outside",
    build(p, o) {
      p.box(o, [1.2, 0.16, 0.5], [0, 0, 0], DARK)
      const colors = ["#e58a9a", "#f0c36a", "#c98fe0", "#e58a9a", "#f0c36a"]
      colors.forEach((c, i) => {
        const [x, z] = [-0.46 + i * 0.23, i % 2 ? 0.1 : -0.1]
        p.ball(o, 0.13, [x, 0.26, z], LEAF)
        p.ball(o, 0.08, [x, 0.4, z], c)
      })
    },
  },
  {
    id: "lounger",
    label: t("Transat"),
    room: "outside",
    build(p, o) {
      p.box(o, [0.65, 0.08, 1.3], [0, 0.26, 0.3], "#e9edf8")
      p.box(o, [0.65, 0.08, 0.75], [0, 0.4, -0.6], "#e9edf8").rotation.x = 0.6
      for (const i of SIDES)
        for (const z of [0.85, -0.2])
          p.box(o, [0.06, 0.27, 0.06], [i * 0.26, 0, z], WOOD)
    },
  },
  {
    id: "parasol",
    label: t("Parasol"),
    room: "outside",
    build(p, o) {
      p.cylinder(o, [0.25, 0.25, 0.08], [0, 0, 0], "#8892b0")
      p.cylinder(o, [0.03, 0.03, 2.3], [0, 0, 0], "#e6eaf6")
      p.cylinder(o, [0.04, 1.4, 0.45], [0, 2, 0], "#e8a06a")
    },
  },
  {
    id: "pool",
    label: t("Piscine"),
    room: "outside",
    build(p, o) {
      p.box(o, [6, 0.16, 3.2], [0, 0, 0], "#e6eaf6")
      p.box(o, [5.4, 0.03, 2.6], [0, 0.15, 0], "#3fa9dd", { roughness: 0.15 })
    },
  },
  {
    id: "barbecue",
    label: t("Barbecue"),
    room: "outside",
    build(p, o) {
      p.cylinder(o, [0.3, 0.2, 0.25], [0, 0.6, 0], "#222b4d")
      p.cylinder(o, [0.28, 0.28, 0.02], [0, 0.85, 0], "#8892b0")
      for (const [x, z] of [
        [-0.18, 0.12],
        [0.18, 0.12],
        [0, -0.2],
      ])
        p.cylinder(o, [0.02, 0.02, 0.62], [x, 0, z], "#4a5270")
    },
  },
  {
    id: "path",
    label: t("Allée"),
    room: "outside",
    build: (p, o) => void p.box(o, [1.2, 0.04, 3], [0, 0, 0], "#7c849b"),
  },
  {
    id: "stairs",
    label: t("Escalier"),
    room: "other",
    build(p, o) {
      for (let i = 0; i < 12; i++)
        p.box(
          o,
          [0.95, 0.225 * (i + 1), 0.27],
          [0, 0, 1.5 - i * 0.27],
          i % 2 ? WOOD : "#a97e55"
        )
    },
  },
  {
    id: "bench",
    label: t("Banc"),
    room: "other",
    build: (p, o) => void p.box(o, [1.3, 0.42, 0.4], [0, 0, 0], WOOD),
  },
  {
    id: "washer",
    label: t("Lave-linge"),
    room: "other",
    build(p, o) {
      p.box(o, [0.6, 0.86, 0.62], [0, 0, 0], WHITE)
      p.cylinder(o, [0.2, 0.2, 0.03], [0, 0.42, 0.31], "#2a3358").rotation.x =
        Math.PI / 2
    },
  },
  {
    id: "water_heater",
    label: t("Chauffe-eau"),
    room: "other",
    build: (p, o) => void p.cylinder(o, [0.3, 0.3, 1.5], [0, 0, 0], "#e6eaf6"),
  },
  { id: "car", label: t("Voiture"), room: "outside", build: car },
  {
    id: "solar_panels",
    label: t("Panneaux solaires"),
    room: "outside",
    build(p, o) {
      const tilted = new THREE.Group()
      tilted.position.set(0, 0.75, 0)
      tilted.rotation.x = 0.5
      o.add(tilted)
      solarPanels(p, tilted, 3, 1)
      for (const x of [-1.4, 0, 1.4])
        p.box(o, [0.06, 1.05, 0.06], [x, 0, -0.55], "#8892b0")
      for (const x of [-1.4, 0, 1.4])
        p.box(o, [0.06, 0.35, 0.06], [x, 0, 0.6], "#8892b0")
    },
  },
  {
    id: "battery",
    label: t("Batterie"),
    room: "other",
    build: (p, o) => void homeBattery(p, o),
  },
  {
    id: "meter",
    label: t("Compteur électrique"),
    room: "outside",
    build: powerMeter,
  },
]

export const FURNITURE: ReadonlyMap<string, Furniture> = new Map(
  [...list, ...KIT_FURNITURE].map((f) => [f.id, f])
)

/** What lies flat on the floor or hangs on a wall: no shadow under it. */
export const FLAT = new Set([
  "rug",
  "stairs",
  "path",
  "k-rugRound",
  "k-path_stone",
  "k-path_stoneCircle",
  "k-path_wood",
  "k-kitchenCabinetUpper",
  "k-bathroomCabinet",
])

/** A piece of furniture, on the middle of its base; empty when this version does not know it. */
export function buildFurniture(p: Paint, kind: string): THREE.Group {
  const o = new THREE.Group()
  const f = FURNITURE.get(kind)
  if (f) ((p.fine && f.fine) || f.build)(p, o)
  return o
}

/** What a model spans. */
export function modelBox(p: Paint, kind: string): THREE.Box3 {
  return new THREE.Box3().setFromObject(buildFurniture(p, kind))
}
