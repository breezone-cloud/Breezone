import { describe, expect, it } from "vitest"
import { planRooms } from "@/lib/import-home"

const room = (id: string, name: string, floor: string | null) => ({
  id,
  name,
  floor,
  devices: 1,
})

describe("planRooms", () => {
  const rooms = [
    room("a", "Salon", "Rez-de-chaussée"),
    room("b", "Couloir", "Rez-de-chaussée"),
    room("c", "Couloir", "Étage"),
    room("d", "Garage", null),
  ]
  const names = (here: string[], floors: boolean) =>
    planRooms(
      rooms,
      here.map((name) => ({ name })),
      floors
    ).map((r) => [r.name, r.exists])

  it("puts the floor before the name when asked", () => {
    expect(names([], true)).toEqual([
      ["Rez-de-chaussée · Salon", false],
      ["Rez-de-chaussée · Couloir", false],
      ["Étage · Couloir", false],
      ["Garage", false],
    ])
    expect(names([], false).map(([n]) => n)).toEqual([
      "Salon",
      "Couloir",
      "Couloir",
      "Garage",
    ])
  })

  it("keeps the room this home already has, but never one of two alike", () => {
    expect(names(["salon ", "Couloir", "étage · couloir"], true)).toEqual([
      ["salon ", true],
      ["Rez-de-chaussée · Couloir", false],
      ["étage · couloir", true],
      ["Garage", false],
    ])
  })
})
