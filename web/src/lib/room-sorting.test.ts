import { describe, expect, it } from "vitest"
import type { DeviceView, Installation, Room } from "@/lib/api"
import { guessRoom, inTheHouse, sortByRoom, words } from "@/lib/room-sorting"

const rooms = (...names: string[]) =>
  names.map((name, i) => ({ id: i + 1, name, position: i }) as Room)
const guess = (name: string, ...names: string[]) =>
  guessRoom(name, rooms(...names))?.name ?? null

describe("the room a name tells", () => {
  it("splits the names written in one word", () => {
    expect(words("RdcCuisine")).toEqual(["rdc", "cuisine"])
    expect(words("RDCCuisine2")).toEqual(["rdc", "cuisine", "2"])
    expect(words("Entrée - côté rue")).toEqual(["entree", "cote", "rue"])
  })
  it("finds a room in the name, accents and cut end included", () => {
    expect(guess("RdcCuisine", "Salon", "Cuisine")).toBe("Cuisine")
    expect(guess("EtageReunio", "Réunion")).toBe("Réunion")
    expect(guess("Volet cuisine 2", "Cuisine")).toBe("Cuisine")
  })
  it("says nothing rather than a wrong room", () => {
    expect(guess("Salonique", "Salon")).toBeNull()
    expect(guess("Volet 1", "Salon")).toBeNull()
    expect(guess("Porte salon cuisine", "Salon", "Cuisine")).toBeNull()
    expect(guess("Chambre 3", "Chambre", "Chambre 2")).toBeNull()
  })
  it("takes the most precise room", () => {
    expect(guess("Chambre 2 volet", "Chambre", "Chambre 2")).toBe("Chambre 2")
  })
})

const device = (d: Partial<DeviceView>) =>
  ({
    id: 1,
    name: "",
    kind: "light",
    traits: ["light@1.0"],
    installation_id: null,
    room_id: null,
    ...d,
  }) as DeviceView

describe("the devices to place", () => {
  it("leaves out what is not in a room", () => {
    const of = (kind: string, ...traits: string[]) =>
      inTheHouse({ kind, traits, source: "" })
    expect(of("gateway", "gateway@1.0")).toBe(false)
    expect(of("sensor", "generic.sensor@1.1")).toBe(false)
    expect(of("sensor", "environment.sensor@1.0")).toBe(true)
    expect(of("shutter", "cover.position@1.0")).toBe(true)
    expect(
      inTheHouse({
        kind: "other",
        traits: ["generic.button@1.0"],
        source: "internet",
      })
    ).toBe(false)
  })
  it("shows nothing of another installation", () => {
    const here = { id: 1, access: "local" } as Installation
    const there = {
      id: 2,
      access: "node",
      node: { id: 7 },
    } as unknown as Installation
    const list = [
      device({ id: 1, installation_id: 1 }),
      device({ id: 2, installation_id: 2 }),
      device({ id: 3, node_id: 7, room_id: 4 }),
      device({ id: 4, room_id: 5 }),
      device({ id: 5, kind: "gateway", traits: ["gateway@1.0"] }),
    ]
    const got = sortByRoom(list, here, [here, there])
    expect(got.toPlace.map((d) => d.id)).toEqual([1])
    expect(got.placed.map((d) => d.id)).toEqual([4])
    expect(got.others.map((d) => d.id)).toEqual([5])
  })
})
