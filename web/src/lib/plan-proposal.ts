import type { Room } from "@/lib/api"
import type { HomePlan, PlanRoom } from "@/lib/home-plan"

// What an assistant proposes, before it is accepted.

const roomsOf = (plan: HomePlan) =>
  plan.buildings.flatMap((b) => b.levels.flatMap((l) => l.rooms))

/** The plan with these rooms linked to the rooms of Breezone (by the id of the plan). */
export function linkRooms(
  plan: HomePlan,
  links: ReadonlyMap<string, Pick<Room, "id" | "name">>
): HomePlan {
  if (!links.size) return plan
  const link = (r: PlanRoom): PlanRoom => {
    const to = links.get(r.id)
    return to ? { ...r, room_id: to.id, name: to.name } : r
  }
  return {
    ...plan,
    buildings: plan.buildings.map((b) => ({
      ...b,
      levels: b.levels.map((l) => ({ ...l, rooms: l.rooms.map(link) })),
    })),
  }
}

const plain = (name: string) =>
  name
    .trim()
    .normalize("NFD")
    .replace(/\p{Mn}/gu, "")
    .toLowerCase()

/** The plan with its rooms linked to those of Breezone of the same name, each once. */
export function linkSameNames(
  plan: HomePlan,
  known: Pick<Room, "id" | "name">[]
): HomePlan {
  const taken = new Set(roomsOf(plan).map((r) => r.room_id))
  const links = new Map<string, Pick<Room, "id" | "name">>()
  for (const r of roomsOf(plan)) {
    if (r.room_id !== undefined) continue
    const same = known.find(
      (k) => !taken.has(k.id) && plain(k.name) === plain(r.name)
    )
    if (!same) continue
    taken.add(same.id)
    links.set(r.id, same)
  }
  return linkRooms(plan, links)
}

/** The rooms Breezone does not have. */
export const unknownRooms = (plan: HomePlan) =>
  roomsOf(plan).filter((r) => !r.out && r.room_id === undefined)

export const countOf = (plan: HomePlan) => ({
  levels: plan.buildings.reduce((n, b) => n + b.levels.length, 0),
  rooms: roomsOf(plan).length,
  devices: plan.devices.length,
})
