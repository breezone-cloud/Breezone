import { expect, it } from "vitest"
import { searchBlocks } from "@/lib/block-search"

const entries = [
  { label: "Débit descendant", group: "Connexion internet" },
  { label: "Météo", group: "Vue d'ensemble" },
]

it("finds a block by its name or its section, without the accents", () => {
  expect(searchBlocks(entries, "debit INTERNET")).toEqual([entries[0]])
  expect(searchBlocks(entries, "meteo")).toEqual([entries[1]])
  expect(searchBlocks(entries, "volet")).toEqual([])
  expect(searchBlocks(entries, "  ")).toEqual(entries)
})
