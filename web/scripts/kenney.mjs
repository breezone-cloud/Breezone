// Packs the chosen models of two kits of Kenney (kenney.nl, CC0) for the furniture of the 3D home:
// at their real size, their colours named after the matters of the styles (`home3d/kit.ts`).
// Usage: node scripts/kenney.mjs <Furniture Kit, unzipped> <Nature Kit, unzipped>
import { readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"

const [furniture, nature] = process.argv.slice(2)
if (!nature)
  throw new Error("two folders: the Furniture Kit and the Nature Kit")

// Width, height, depth in metres (0: in proportion), then how high it hangs.
const FURNITURE = {
  loungeSofaCorner: [2.4, 0.85, 2.4],
  loungeSofaLong: [2.4, 0.85, 1.9],
  loungeSofaOttoman: [0.9, 0.42, 0.9],
  loungeChairRelax: [0.8, 1, 1.1],
  tableCoffeeGlass: [1.2, 0.42, 0.73],
  tableCoffeeSquare: [0.8, 0.42, 0.8],
  sideTable: [1.1, 0.8, 0.42],
  cabinetTelevisionDoors: [1.7, 0.5, 0.48],
  bookcaseOpen: [0.9, 1.9, 0.4],
  bookcaseClosedWide: [1.7, 1.8, 0.4],
  bookcaseOpenLow: [0.9, 0.9, 0.4],
  rugRound: [2, 0.02, 2],
  pottedPlant: [0.5, 1.5, 0.55],
  coatRackStanding: [0.5, 1.75, 0.5],
  tableRound: [1.1, 0.74, 1.1],
  tableCloth: [1.7, 0.75, 0.9],
  chair: [0.42, 0.92, 0.42],
  chairCushion: [0.42, 0.92, 0.42],
  stoolBar: [0.42, 0.75, 0.38],
  kitchenBar: [0.9, 1.05, 0.5],
  kitchenCabinet: [0.6, 0.9, 0.62],
  kitchenCabinetUpper: [0.6, 0.7, 0.36, 1.45],
  kitchenCabinetCornerInner: [0.9, 0.9, 0.9],
  kitchenStoveElectric: [0.6, 0.9, 0.62],
  kitchenFridgeBuiltIn: [0.6, 2, 0.62],
  kitchenFridgeSmall: [0.6, 1.3, 0.6],
  trashcan: [0.3, 0.6, 0.33],
  bedBunk: [1.05, 1.6, 2.05],
  cabinetBedDrawer: [0.45, 0.45, 0.38],
  benchCushionLow: [1.1, 0.45, 0.45],
  bathroomCabinet: [0.5, 0.8, 0.25, 1.2],
  bathroomSink: [0.55, 0.9, 0.46],
  chairDesk: [0.62, 1.1, 0.6],
  deskCorner: [1.7, 0.75, 1.7],
  dryer: [0.6, 0.86, 0.62],
  washerDryerStacked: [0.6, 1.72, 0.62],
  cardboardBoxClosed: [0.45, 0.5, 0.45],
}
const NATURE = {
  tree_default: [0, 5.2, 0],
  tree_oak: [0, 6, 0],
  tree_detailed: [0, 5, 0],
  tree_thin: [0, 6, 0],
  tree_small: [0, 2.6, 0],
  tree_cone: [0, 4.5, 0],
  tree_pineRoundA: [0, 6, 0],
  tree_pineTallA_detailed: [0, 8, 0],
  tree_palm: [0, 5, 0],
  tree_palmDetailedTall: [0, 7, 0],
  plant_bushDetailed: [1.4, 0, 0],
  plant_flatTall: [0, 0.9, 0],
  grass_large: [0.8, 0, 0],
  flower_redA: [0, 0.55, 0],
  flower_purpleA: [0, 0.5, 0],
  flower_yellowA: [0, 0.4, 0],
  cactus_tall: [0, 1.5, 0],
  rock_largeC: [1.5, 0, 0],
  stone_largeA: [1.4, 0, 0],
  stump_round: [0.6, 0, 0],
  log_stack: [0, 0, 1.4],
  campfire_stones: [1, 0, 0],
  fence_simple: [2, 0.9, 0.12],
  fence_planks: [2, 1.1, 0.12],
  fence_gate: [1.6, 0.9, 0.12],
  pot_large: [0.8, 0, 0],
  path_stone: [1.4, 0.05, 0.8],
  path_stoneCircle: [1.5, 0.05, 1.4],
  path_wood: [1.6, 0.05, 0.85],
  crop_pumpkin: [0.5, 0, 0],
  crops_leafsStageB: [0, 0.8, 0],
  tent_detailedClosed: [2.6, 0, 0],
  canoe: [0, 0, 3.8],
  bridge_wood: [2, 0, 0],
}

const round = (v) => Math.round(v * 1000) / 1000
const materials = []
const models = {}

/** `turned`: its back is where the front of ours is. */
function pack(name, file, [w, h, d, up = 0], turned = false) {
  const points = []
  const parts = new Map()
  let part
  for (const line of readFileSync(file, "utf8").split("\n")) {
    const [word, ...rest] = line.trim().split(/\s+/)
    if (word === "v") points.push(rest.slice(0, 3).map(Number))
    if (word === "usemtl") {
      if (!parts.has(rest[0])) parts.set(rest[0], [])
      part = parts.get(rest[0])
    }
    if (word === "f") {
      const corners = rest.map((c) => parseInt(c) - 1)
      for (let i = 2; i < corners.length; i++)
        part.push(corners[0], corners[i - 1], corners[i])
    }
  }
  // Points no face uses do not count.
  const used = [...new Set([...parts.values()].flat())].map((i) => points[i])
  const lo = [0, 1, 2].map((a) => Math.min(...used.map((p) => p[a])))
  const size = lo.map((v, a) => Math.max(...used.map((p) => p[a])) - v)
  const wanted = [w, h, d]
  const one = Math.max(...wanted.map((v, a) => v / size[a]))
  const scale = wanted.map((v, a) => (v ? v / size[a] : one))
  const way = turned ? -1 : 1
  const place = (p) => {
    const x = way * (p[0] - lo[0] - size[0] / 2) * scale[0]
    const z = way * (p[2] - lo[2] - size[2] / 2) * scale[2]
    return [x, (p[1] - lo[1]) * scale[1] + up, z]
  }
  models[name] = [...parts]
    .filter(([, at]) => at.length)
    .map(([material, at]) => {
      let m = materials.indexOf(material)
      if (m < 0) m = materials.push(material) - 1
      const known = new Map()
      const list = []
      const index = at.map((i) => {
        const p = place(points[i]).map(round)
        const key = p.join()
        if (!known.has(key)) {
          known.set(key, known.size)
          list.push(...p.map((v) => Math.round(v * 1000)))
        }
        return known.get(key)
      })
      const base64 = (a) => Buffer.from(a.buffer).toString("base64")
      return [m, base64(new Int16Array(list)), base64(new Uint16Array(index))]
    })
}

for (const [name, size] of Object.entries(FURNITURE))
  pack(name, join(furniture, "Models", `${name}.obj`), size, true)
for (const [name, size] of Object.entries(NATURE))
  pack(name, join(nature, "Models/OBJ format", `${name}.obj`), size)

const out = new URL("../public/models/kenney.json", import.meta.url)
const text = JSON.stringify({
  license: "Furniture Kit and Nature Kit by Kenney (kenney.nl), CC0 1.0",
  materials,
  models,
})
writeFileSync(out, text)
console.log(`${Object.keys(models).length} models, ${text.length >> 10} KB`)
