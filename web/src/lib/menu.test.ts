import { describe, expect, it } from "vitest"
import type { MenuItem } from "@/lib/api"
import { movedEntry, wholeMenu } from "@/lib/menu"

const known = ["overview", "home_3d", "climate", "lights"]
const item = (id: string, hidden = false): MenuItem => ({ id, hidden })
const board: MenuItem = {
  id: "board_1",
  hidden: false,
  board: { name: "Soirée", icon: "moon" },
}
const ids = (list: MenuItem[]) => list.map((x) => x.id)

describe("the menu of an installation", () => {
  it("comes in its usual order", () => {
    expect(ids(wholeMenu([], known))).toEqual(known)
  })

  it("hides the 3D home until it is turned on", () => {
    const shown = (list: MenuItem[]) => ids(list.filter((x) => !x.hidden))
    expect(shown(wholeMenu([], known))).toEqual([
      "overview",
      "climate",
      "lights",
    ])
    expect(shown(wholeMenu([item("lights")], known))).not.toContain("home_3d")
    expect(shown(wholeMenu([item("home_3d")], known))).toContain("home_3d")
  })

  it("keeps a dashboard just added after the sections", () => {
    expect(ids(wholeMenu([board], known))).toEqual([...known, "board_1"])
  })

  it("puts a section never arranged after the one it usually follows", () => {
    const kept = [
      item("lights"),
      board,
      item("overview"),
      item("home_3d", true),
    ]
    const all = wholeMenu(kept, known)
    expect(ids(all)).toEqual([
      "lights",
      "board_1",
      "overview",
      "home_3d",
      "climate",
    ])
    expect(all[3].hidden).toBe(true)
  })

  it("keeps the place of a section it does not know", () => {
    const all = wholeMenu([item("module:x/y", true), item("lights")], known)
    expect(all).toContainEqual(item("module:x/y", true))
  })

  it("moves an entry to the place of another, both ways", () => {
    const all = wholeMenu([board], known)
    expect(ids(movedEntry(all, "board_1", "overview"))[0]).toBe("board_1")
    expect(ids(movedEntry(all, "overview", "climate"))).toEqual([
      "home_3d",
      "climate",
      "overview",
      "lights",
      "board_1",
    ])
    expect(movedEntry(all, "gone", "overview")).toBe(all)
  })
})
