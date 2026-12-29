import * as THREE from "three"
import { describe, expect, it } from "vitest"
import { separated, type Part } from "./model-import"
import { piecesOf, type FileObject } from "./model-pieces"

/** A box from its corner, as one mesh of the file. */
const box = (
  size: [number, number, number],
  [x, y, z]: [number, number, number],
  color = "#aaaaaa"
): Part => {
  const g = new THREE.BoxGeometry(...size).toNonIndexed()
  g.translate(x + size[0] / 2, y + size[1] / 2, z + size[2] / 2)
  return {
    color,
    opacity: 1,
    map: null,
    position: new Float32Array(g.attributes.position.array),
    normal: new Float32Array(g.attributes.normal.array),
    uv: null,
  }
}
const loose = (...parts: Part[]): FileObject[] =>
  parts.map((p) => ({ name: "", parts: [p], whole: false }))

/** 1.6 × 0.8 m, a top of another colour on four legs. */
const table = (x: number, z: number) => [
  box([1.6, 0.04, 0.8], [x, 0.7, z], "#775533"),
  ...[0, 1.55].flatMap((a) =>
    [0, 0.75].map((b) => box([0.05, 0.7, 0.05], [x + a, 0, z + b]))
  ),
]
/** Its seat is under the table; its back rises over it, 10 cm away. */
const chair = (x: number, z: number) => [
  box([0.45, 0.45, 0.45], [x, 0, z]),
  box([0.45, 0.5, 0.05], [x, 0.45, z + 0.4]),
]
const triangles = (parts: Part[]) =>
  parts.reduce((n, p) => n + p.position.length / 9, 0)

describe("the furniture of a 3D file", () => {
  it("is told by what touches: a table, the chair under it, the rug", () => {
    const rug = box([3, 0.01, 2], [0, 0, 0])
    const found = piecesOf(loose(rug, ...table(0.5, 0.2), ...chair(1, 0.65)))
    expect(found.map((p) => triangles(p.parts)).sort((a, b) => a - b)).toEqual([
      12, 24, 60,
    ])
  })

  it("a lamp and its cable are one", () => {
    const found = piecesOf(
      loose(
        box([0.02, 1, 0.02], [1.19, 2.01, 1.19]),
        box([0.4, 0.2, 0.4], [1, 1.8, 1])
      )
    )
    expect(found).toHaveLength(1)
  })

  it("the furniture of a whole room put together is separated too", () => {
    const all = [...table(0, 0), ...table(4, 3)]
    const found = piecesOf([{ name: "Salon", parts: all, whole: true }])
    expect(found).toHaveLength(2)
  })

  it("keeps what its author made one thing", () => {
    const [top, ...legs] = table(0, 0)
    const found = piecesOf([
      {
        name: "Lampe",
        parts: [box([0.2, 0.4, 0.2], [0.5, 0.74, 0.3])],
        whole: true,
      },
      ...loose(top, ...legs),
    ])
    expect(found.map((p) => p.name)).toEqual(["Lampe", ""])
  })

  it("a floor imported in one block is separated, each piece around its middle", () => {
    const all = separated({
      shell: [box([8, 2.5, 0.2], [0, 0, 0])],
      furniture: [...table(1, 1), ...table(5, 3)],
      roof: [],
      land: [],
      pieces: [],
    })
    expect(all.shell).toHaveLength(1)
    expect(all.furniture).toEqual([])
    expect(all.pieces.map((p) => p.at).sort((a, b) => a[0] - b[0])).toEqual([
      [1.8, 1.4],
      [5.8, 3.4],
    ])
    const xs = all.pieces[0].parts.flatMap((p) =>
      [...p.position].filter((_, i) => i % 3 === 0)
    )
    expect(Math.min(...xs)).toBeCloseTo(-0.8)
    expect(Math.max(...xs)).toBeCloseTo(0.8)
  })
})
