import { describe, expect, it } from "vitest"
import reference from "../../../docs/API.md?raw"
import { FURNITURE } from "@/components/home3d/furniture"
import { LOOKS } from "@/components/home3d/looks"
import type { HomePlan, PlanRoom } from "./home-plan"
import { linkRooms, linkSameNames, unknownRooms } from "./plan-proposal"

const room = (id: string, name: string, more: Partial<PlanRoom> = {}) => ({
  id,
  name,
  poly: [],
  cover: "roof" as const,
  ...more,
})
const plan = (...rooms: PlanRoom[]): HomePlan => ({
  version: 1,
  site: { w: 20, d: 20, north: 0, items: [] },
  buildings: [
    {
      id: "b",
      name: "Maison",
      x: 0,
      y: 0,
      rot: 0,
      roof: "flat",
      ground: 0,
      levels: [
        {
          id: "l",
          name: "RDC",
          h: 2.5,
          slab: 0.2,
          rooms,
          openings: [],
          items: [],
        },
      ],
    },
  ],
  devices: [],
})
const links = (p: HomePlan) =>
  p.buildings[0].levels[0].rooms.map((r) => r.room_id)

describe("a proposed plan", () => {
  it("links the rooms of the same name, each once", () => {
    const p = linkSameNames(
      plan(
        room("a", "entree "),
        room("b", "Chambre"),
        room("c", "Chambre"),
        room("d", "Salon", { room_id: 3 }),
        room("e", "Cuisine")
      ),
      [
        { id: 1, name: "Entrée" },
        { id: 2, name: "Chambre" },
        { id: 3, name: "Cuisine" },
      ]
    )
    expect(links(p)).toEqual([1, 2, undefined, 3, undefined])
  })

  it("asks for the rooms Breezone does not have, but those outside", () => {
    const p = plan(room("a", "Buanderie"), room("b", "Jardin", { out: true }))
    expect(unknownRooms(p).map((r) => r.id)).toEqual(["a"])
    const made = linkRooms(p, new Map([["a", { id: 9, name: "Buanderie" }]]))
    expect(unknownRooms(made)).toEqual([])
    expect(links(made)).toEqual([9, undefined])
  })
})

describe("the reference an assistant reads", () => {
  // The line that starts so, its words between backquotes.
  const words = (start: string) => {
    const from = reference.indexOf(start)
    expect(from, start).toBeGreaterThan(0)
    const text = reference.slice(from + start.length).split(/\n(?:- |\n)/)[0]
    return [...text.matchAll(/`([\w-]+)`/g)].map((m) => m[1])
  }
  it("names the furniture and the looks of the web", () => {
    const own = [...FURNITURE.keys()].filter((k) => !k.startsWith("k-"))
    const said = words("- `kind` d'un meuble :").filter((k) => k !== "k-")
    expect(said.sort()).toEqual(own.sort())
    expect(words("- `look` d'un appareil :").sort()).toEqual(
      LOOKS.map((l) => l.id as string).sort()
    )
  })
})
