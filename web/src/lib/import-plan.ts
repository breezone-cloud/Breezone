import {
  buildingBox,
  inside,
  levelBox,
  middle,
  newId,
  round,
  stand,
  toSite,
  type HomePlan,
  type PlanBuilding,
  type PlanItem,
  type PlanLevel,
  type PlanOpening,
  type PlanRoom,
  type Point,
} from "@/lib/home-plan"
import { isPiece } from "@/lib/model-import"

// Puts the floors of a 3D file in the plan of the home.

/** Where a floor goes: the id of the one it replaces, "new", `at:<index>` in the floors, "none". */
export type Place = string

export type ImportedLevel = {
  place: Place
  name: string
  h: number
  /** Under it, from the floor below in the file; null: unknown. */
  slab: number | null
  rooms: PlanRoom[]
  model: string
  /** Its file has its furniture. */
  furnished: boolean
  /** That furniture, piece by piece. */
  items?: PlanItem[]
  /** Its windows. */
  openings?: PlanOpening[]
}

export type Imported = {
  /** None: a new building. */
  building: string | null
  name: string
  /** How a new building is turned on the land. */
  rot: number
  /** The one on the ground, in `levels`. */
  ground: number
  levels: ImportedLevel[]
}

/** Each floor on the one of the same rank, the others added; a single one replaces the last seen. */
export function firstPlaces(
  building: PlanBuilding | null,
  count: number,
  ground: number,
  wanted?: Place
): Place[] {
  if (count === 1 && building)
    return [wanted ?? building.levels[building.ground].id]
  return Array.from(
    { length: count },
    (_, i) => building?.levels[building.ground + i - ground]?.id ?? "new"
  )
}

/** The floor the imported ones are lined up on: replaced, or the nearest one. */
export function neighbour(
  building: PlanBuilding | null,
  places: Place[]
): PlanLevel | null {
  if (!building) return null
  const { levels, ground } = building
  const same = levels.find((l) => places.includes(l.id) && levelBox(l))
  if (same) return same
  const at = places.find((p) => p.startsWith("at:"))
  const index = at ? Number(at.slice(3)) : ground
  const near = levels[index > ground ? index - 1 : index] ?? levels[ground]
  return levelBox(near) ? near : null
}

/** For each room found, the one drawn at the same place on the floor it replaces, once. */
export function sameRooms(
  drawn: PlanRoom[],
  found: Point[][]
): (PlanRoom | undefined)[] {
  const left = new Set(drawn.filter((r) => !r.out))
  return found.map((poly) => {
    const at = middle(poly)
    for (const room of left)
      if (inside(room.poly, at) && inside(poly, middle(room.poly))) {
        left.delete(room)
        return room
      }
    return undefined
  })
}

/** The furniture that does not come from the 3D model of its floor. */
export const withoutPieces = (items: PlanItem[]) =>
  items.filter((i) => !isPiece(i.kind))

const levelFrom = (l: ImportedLevel, old?: PlanLevel): PlanLevel => ({
  id: old?.id ?? newId("l"),
  name: old?.name ?? l.name,
  h: l.h,
  slab: l.slab ?? old?.slab ?? 0.2,
  rooms: l.rooms,
  openings: l.openings ?? [],
  items: l.furnished ? (l.items ?? []) : withoutPieces(old?.items ?? []),
  model: l.model,
  ...(old?.image ? { image: old.image } : {}),
})

export function withImport(plan: HomePlan, from: Imported): HomePlan {
  const kept = from.levels.filter((l) => l.place !== "none")
  if (!kept.length) return plan
  const known = plan.buildings.find((b) => b.id === from.building)
  if (!known) return withNew(plan, from, kept)

  const levels = [...known.levels]
  const groundId = known.levels[known.ground].id
  /** Where the last one went: the next goes over it. */
  let last = -1
  kept.forEach((l, i) => {
    const old = levels.findIndex((x) => x.id === l.place)
    if (old >= 0) {
      levels[old] = levelFrom(l, levels[old])
      last = old
      return
    }
    let at = last + 1
    if (l.place.startsWith("at:")) at = Number(l.place.slice(3))
    else if (last < 0) {
      const next = kept
        .slice(i + 1)
        .map((x) => levels.findIndex((y) => y.id === x.place))
        .find((k) => k >= 0)
      at = next ?? levels.length
    }
    levels.splice(at, 0, levelFrom(l))
    last = at
  })
  const ground = levels.findIndex((l) => l.id === groundId)
  return {
    ...plan,
    buildings: plan.buildings.map((b) =>
      b === known ? { ...b, ground, levels } : b
    ),
  }
}

/** A building of its own: alone in the middle of the land, or on the right of the others. */
function withNew(
  plan: HomePlan,
  from: Imported,
  kept: ImportedLevel[]
): HomePlan {
  const { site } = plan
  const levels = kept.map((l) => levelFrom(l))
  const ground = Math.max(0, kept.indexOf(from.levels[from.ground]))
  const b = stand(
    {
      id: newId("b"),
      name: from.name,
      x: 0,
      y: 0,
      rot: 0,
      roof: "flat",
      ground,
      levels,
    },
    [0, 0],
    from.rot
  )
  const corners = (x: PlanBuilding) => {
    const { x0, y0, x1, y1 } = buildingBox(x)
    return (
      [
        [x0, y0],
        [x1, y0],
        [x1, y1],
        [x0, y1],
      ] as Point[]
    ).map((p) => toSite(x, p))
  }
  const own = corners(b)
  const [half, deep] = [0, 1].map((k) =>
    Math.max(...own.map((p) => Math.abs(p[k as 0 | 1])))
  )
  const right = Math.max(
    ...plan.buildings.flatMap((x) => corners(x).map((p) => p[0])),
    -Infinity
  )
  const others = plan.buildings.length > 0
  const w = Math.max(
    site.w,
    Math.ceil(others ? right + 2 * half + 5 : 2 * half + 6)
  )
  const d = Math.max(site.d, Math.ceil(2 * deep + 6))
  const x = others ? right + 2 + half : w / 2
  return {
    ...plan,
    site: { ...site, w: Math.min(500, w), d: Math.min(500, d) },
    buildings: [...plan.buildings, stand(b, [round(x), round(d / 2)])],
  }
}
