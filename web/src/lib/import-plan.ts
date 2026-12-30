import {
  buildingBox,
  inside,
  levelBox,
  middle,
  nearestInside,
  newId,
  round,
  stand,
  toSite,
  type Box,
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
  /** What the file draws around the home, in the frame of its floors. */
  land?: Box | null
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

/** What tells a piece of a 3D file from another: its name, if it has one, and its size. */
export type PieceLook = { name: string; size: [number, number, number] }
export type LookOf = (
  model: string | undefined,
  kind: string
) => PieceLook | null

/** The same thing measured in two files differs by no more than this, or by a tenth. */
const CLOSE = 0.05
/** How far the same thing may have gone in the new file: more when its name tells it. */
const [NAMED, NAMELESS] = [3, 1]

const alike = (a: PieceLook, b: PieceLook) =>
  a.name === b.name &&
  a.size.every((v, k) => Math.abs(v - b.size[k]) < Math.max(CLOSE, v * 0.1))

/** The furniture of the file with the devices of the one it replaces, each on the same thing. */
function linked(l: ImportedLevel, old: PlanLevel, look: LookOf): PlanItem[] {
  const items = l.items ?? []
  const looks = items.map((i) => look(l.model, i.kind))
  const pairs = old.items.flatMap((from) => {
    if (from.device_id === undefined || !isPiece(from.kind)) return []
    const was = look(old.model, from.kind)
    if (!was) return []
    return items.flatMap((to, k) => {
      const is = looks[k]
      const far = Math.hypot(to.x - from.x, to.y - from.y)
      if (!is || !alike(was, is) || far > (was.name ? NAMED : NAMELESS))
        return []
      return [{ from, to, far }]
    })
  })
  const found = new Map<PlanItem, PlanItem>()
  const taken = new Set<PlanItem>()
  for (const { from, to } of pairs.sort((a, b) => a.far - b.far)) {
    if (taken.has(from) || found.has(to)) continue
    taken.add(from)
    found.set(to, from)
  }
  return items.map((i) => {
    const from = found.get(i)
    return from
      ? { ...i, device_id: from.device_id, ...(from.aim && { aim: from.aim }) }
      : i
  })
}

/** The furniture put by hand stays, but on a floor drawn by hand: the file has its own then. */
function furnitureOf(
  l: ImportedLevel,
  old: PlanLevel | undefined,
  look: LookOf
): PlanItem[] {
  const own = withoutPieces(old?.items ?? [])
  if (!l.furnished) return own
  if (!old) return l.items ?? []
  return [
    ...linked(l, old, look),
    ...own.filter((i) => old.model || i.device_id !== undefined),
  ]
}

/** On the outer face of a wall, a device is this far from its room at most. */
const BESIDE = 0.6

/** The devices of the plan that an import leaves without a place, or out of the home. */
export function strandedBy(
  before: HomePlan,
  after: HomePlan
): { device_id: number; why: "furniture" | "outside" }[] {
  const levels = (p: HomePlan) => p.buildings.flatMap((b) => b.levels)
  const items = (p: HomePlan) =>
    levels(p).flatMap((l) => l.items.map((i) => i.device_id))
  const still = new Set([
    ...items(after),
    ...after.site.items.map((i) => i.device_id),
    ...after.devices.map((d) => d.device_id),
  ])
  const gone = [...new Set(items(before))].flatMap((device_id) =>
    device_id === undefined || still.has(device_id)
      ? []
      : [{ device_id, why: "furniture" as const }]
  )
  const holds = (p: HomePlan, d: HomePlan["devices"][number]) => {
    const l = levels(p).find((l) => l.id === d.level)
    const at: Point = [d.x, d.y]
    return (
      !!l &&
      (l.rooms.some((r) => inside(r.poly, at)) ||
        !!nearestInside(l, at, BESIDE))
    )
  }
  const out = after.devices.flatMap((d) => {
    const old = before.devices.find((x) => x.device_id === d.device_id)
    return d.level && old && holds(before, old) && !holds(after, d)
      ? [{ device_id: d.device_id, why: "outside" as const }]
      : []
  })
  return [...gone, ...out]
}

const levelFrom = (
  l: ImportedLevel,
  look: LookOf,
  old?: PlanLevel
): PlanLevel => ({
  id: old?.id ?? newId("l"),
  name: old?.name ?? l.name,
  h: l.h,
  slab: l.slab ?? old?.slab ?? 0.2,
  rooms: l.rooms,
  openings: l.openings ?? [],
  items: furnitureOf(l, old, look),
  model: l.model,
  ...(old?.image ? { image: old.image } : {}),
})

/** `look`: what the furniture of the 3D models read is like. */
export function withImport(
  plan: HomePlan,
  from: Imported,
  look: LookOf = () => null
): HomePlan {
  const kept = from.levels.filter((l) => l.place !== "none")
  if (!kept.length) return plan
  const known = plan.buildings.find((b) => b.id === from.building)
  if (!known) return withNew(plan, from, kept, look)

  const levels = [...known.levels]
  const groundId = known.levels[known.ground].id
  /** Where the last one went: the next goes over it. */
  let last = -1
  kept.forEach((l, i) => {
    const old = levels.findIndex((x) => x.id === l.place)
    if (old >= 0) {
      levels[old] = levelFrom(l, look, levels[old])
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
    levels.splice(at, 0, levelFrom(l, look))
    last = at
  })
  const ground = levels.findIndex((l) => l.id === groundId)
  const next = { ...known, ground, levels }
  return holding(
    {
      ...plan,
      buildings: plan.buildings.map((b) => (b === known ? next : b)),
    },
    next,
    from.land
  )
}

/** The plan with its models under the ids the server gave them. */
export const withModels = (
  plan: HomePlan,
  ids: ReadonlyMap<string, string>
): HomePlan => ({
  ...plan,
  buildings: plan.buildings.map((b) => ({
    ...b,
    levels: b.levels.map((l) => {
      const model = l.model && ids.get(l.model)
      return model ? { ...l, model } : l
    }),
  })),
})

/** The land made large enough for what comes with a building; `alone`: of that size. */
export function holding(
  plan: HomePlan,
  b: PlanBuilding,
  land: Box | null | undefined,
  alone = false
): HomePlan {
  if (!land) return plan
  const { x0, y0, x1, y1 } = land
  const corners = (
    [
      [x0, y0],
      [x1, y0],
      [x1, y1],
      [x0, y1],
    ] as Point[]
  ).map((p) => toSite(b, p))
  const { site } = plan
  const side = (k: 0 | 1, size: number) => {
    const all = corners.map((p) => p[k])
    const lo = alone ? Math.min(...all) : Math.min(0, ...all)
    const hi = alone ? Math.max(...all) : Math.max(size, ...all)
    return { by: round(-lo), size: Math.min(500, Math.max(4, round(hi - lo))) }
  }
  const [w, d] = [side(0, site.w), side(1, site.d)]
  const moved = <T extends { x: number; y: number }>(o: T): T => ({
    ...o,
    x: round(o.x + w.by),
    y: round(o.y + d.by),
  })
  const shift = w.by !== 0 || d.by !== 0
  if (!shift && w.size === site.w && d.size === site.d) return plan
  return {
    ...plan,
    site: {
      ...site,
      w: w.size,
      d: d.size,
      items: shift ? site.items.map(moved) : site.items,
    },
    buildings: shift ? plan.buildings.map(moved) : plan.buildings,
    devices: shift
      ? plan.devices.map((x) => (x.level === undefined ? moved(x) : x))
      : plan.devices,
  }
}

/** A building of its own: alone in the middle of the land, or on the right of the others. */
function withNew(
  plan: HomePlan,
  from: Imported,
  kept: ImportedLevel[],
  look: LookOf
): HomePlan {
  const { site } = plan
  const levels = kept.map((l) => levelFrom(l, look))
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
  const around = corners(b)
  const [half, deep] = [0, 1].map((k) =>
    Math.max(...around.map((p) => Math.abs(p[k as 0 | 1])))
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
  const own = stand(b, [round(x), round(d / 2)])
  return holding(
    {
      ...plan,
      site: { ...site, w: Math.min(500, w), d: Math.min(500, d) },
      buildings: [...plan.buildings, own],
    },
    own,
    from.land,
    !others && !site.items.length
  )
}
