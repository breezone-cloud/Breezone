import { describe, expect, it } from "vitest"
import * as THREE from "three"
import { rectangle, type PlanLevel } from "@/lib/home-plan"
import {
  CUT,
  against,
  descents,
  facadeTops,
  facadesOf,
  lowered,
} from "@/lib/model-cutaway"
import { spanOf, type Part } from "@/lib/model-import"
import { blocks } from "@/lib/model-walls"

const block = (
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  z0 = 0,
  z1 = 2.5
) => ({ x0, y0, x1, y1, z0, z1 })
const room = (
  id: string,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  out?: boolean
) => ({
  id,
  name: id,
  poly: rectangle(x0, y0, x1, y1),
  cover: "roof" as const,
  ...(out && { out }),
})

// Two rooms side by side, 8 × 4 m inside, a doorway without a door between them and another to the
// outside, before a balcony with a roof on posts.
const walls: Part = {
  ...blocks(
    [
      block(-0.2, -0.2, 8.3, 0),
      block(-0.2, 0, 0, 4),
      block(8.1, 0, 8.3, 4),
      block(4, 0, 4.1, 2),
      block(4, 2.9, 4.1, 4),
      block(4, 2, 4.1, 2.9, 2.1),
      block(-0.2, 4, 1, 4.2),
      block(1, 4, 2, 4.2, 2.1),
      block(2, 4, 8.3, 4.2),
      // The balcony: its rail, its posts and what they hold.
      block(0, 5.8, 8.1, 6, 0, 1),
      block(0, 5.8, 0.2, 6, 1),
      block(7.9, 5.8, 8.1, 6, 1),
      block(0, 5.8, 8.1, 6, 2.2),
    ],
    "#ffffff"
  ),
  solid: true,
}
const level = {
  h: 2.5,
  rooms: [
    room("a", 0, 0, 4, 4),
    room("b", 4.1, 0, 8.1, 4),
    room("balcony", 0, 4.2, 8.1, 5.8),
  ],
  openings: [
    { id: "d", kind: "door", axis: "x", at: 4.1, from: 1, w: 1 },
  ] as PlanLevel["openings"],
}
const facades = facadesOf([walls], level)
const looking = (x: number, y: number) =>
  facades.filter((f) => f.out[0] === x && f.out[1] === y)

describe("the outside walls of an imported floor", () => {
  it("are those with the outside behind, a balcony too", () => {
    expect(looking(0, -1).map((f) => f.a[1])).toEqual([0, 0])
    expect(
      looking(0, 1)
        .map((f) => f.a[1])
        .sort()
    ).toEqual([4, 4, 5.8])
    // Never the wall between the two rooms.
    expect(
      facades.some((f) => f.a[0] === f.b[0] && /^4/.test(`${f.a[0]}`))
    ).toBe(false)
  })

  it("are not guessed when the walls close nothing", () => {
    const post = blocks([block(0, 0, 0.2, 0.2)], "#ffffff")
    expect(facadesOf([post], { ...level, openings: [] })).toEqual([])
    expect(facadesOf([], level)).toEqual([])
  })

  it("stand from the cut to their top, all along", () => {
    const tops = facadeTops([walls], [], facades)
    expect(tops.length).toBe(4)
    const back = tops.find((t) => t.out[1] === -1)!
    const { min, max } = spanOf(back.parts)
    expect(min.y).toBeCloseTo(CUT, 1)
    expect(max.y).toBeCloseTo(2.5)
    expect([min.x, max.x].map((v) => Math.round(v * 10) / 10)).toEqual([
      -0.2, 8.3,
    ])
    // The partition does not come with it; its place on the wall is closed.
    expect(max.z).toBeLessThan(0.01)
    const patches = back.parts.filter((p) => !p.solid)
    const xs = patches.flatMap((p) =>
      [...p.position].filter((_, i) => !(i % 3))
    )
    const middle = xs.filter((x) => x > 0.1 && x < 8)
    expect(Math.min(...middle)).toBeCloseTo(3.99)
    expect(Math.max(...middle)).toBeCloseTo(4.11)
    expect(spanOf(patches).max.y).toBeCloseTo(2.5)
    // The veil is its outer face, with a thin line on top.
    expect(spanOf([back.veil.face!]).min.z).toBeCloseTo(-0.2)
    const line = spanOf([back.veil.edge!])
    expect(line.min.y).toBeCloseTo(2.5)
    expect(line.max.z - line.min.z).toBeLessThan(0.05)
  })
})

/** One room of 4 × 4 m, `thick` walls all around, and what else its shell holds. */
const alone = (
  thick: number,
  more: ReturnType<typeof block>[] = [],
  sunk = 0
) => {
  const [a, b] = [-thick, 4 + thick]
  const shell: Part = {
    ...blocks(
      [
        block(a, a, b, 0),
        block(a, 4, b, b),
        block(a, 0, 0, 4),
        block(4, 0, b, 4),
        ...more,
      ],
      "#ffffff"
    ),
    solid: true,
  }
  const rooms = [room("a", -sunk, -sunk, 4 + sunk, 4 + sunk)]
  const found = facadesOf([shell], { h: 2.5, rooms, openings: [] })
  const tops = facadeTops([shell], [], found)
  return tops.find((t) => t.out[1] === -1)!
}

describe("the windows and the doors of a wall seen through", () => {
  // The glass of a window in its frame before the first room, and the leaf of the door.
  const glass = {
    ...blocks([block(1, 4.09, 2, 4.11, 0.1, 2)], "#9fd0ff"),
    opacity: 0.2,
  }
  const frame = blocks([block(0.95, 4.05, 2.05, 4.15, 2, 2.1)], "#223344")
  const facing = (parts: Part[], openings: PlanLevel["openings"] = []) =>
    facadeTops([walls, ...parts], [], facades, openings).find(
      (t) => t.out[1] === 1
    )!.fittings

  it("show with their frame, whether the plan has them or not", () => {
    const [pane, around] = facing([glass, frame])
    expect(pane.opacity).toBeGreaterThan(0.2)
    expect(around.color).toBe("#223344")
    expect(around.opacity).toBeGreaterThan(pane.opacity)
    expect(spanOf([pane]).min.y).toBeCloseTo(CUT, 1)
  })

  it("show from the plan where there is no glass", () => {
    const leaf = blocks([block(1, 4.05, 2, 4.1, 0, 2.05)], "#c3a27c")
    expect(facing([leaf])).toEqual([])
    expect(facing([leaf], level.openings).map((p) => p.color)).toEqual([
      "#c3a27c",
    ])
  })
})

describe("the top of an outside wall", () => {
  it("is whole and has its veil when the wall is thick", () => {
    const { parts, veil } = alone(0.75)
    const { min, max } = spanOf(parts)
    expect(min.z).toBeCloseTo(-0.75)
    expect([min.x, max.x].map((v) => Math.round(v * 100))).toEqual([-75, 475])
    expect(spanOf([veil.face!]).min.z).toBeCloseTo(-0.75)
  })

  it("keeps its line behind a sill that sticks out", () => {
    const { veil } = alone(0.2, [block(1, -0.3, 2, -0.2, 1.5, 1.6)])
    const { min, max } = spanOf([veil.edge!])
    expect(min.y).toBeCloseTo(2.5)
    expect(min.x).toBeCloseTo(-0.2)
    expect(max.x).toBeCloseTo(4.2)
  })

  it("keeps its face when the room goes into the wall", () => {
    const { max } = spanOf(alone(0.3, [], 0.12).parts)
    expect(max.z).toBeGreaterThan(-0.001)
    expect(max.z).toBeLessThan(0.03)
  })

  it("does not take the higher wall next to it, nor the roof before it", () => {
    // A low home, a higher one wider by 3 m behind it, a terrace with a roof in the corner.
    const shell: Part = {
      ...blocks(
        [
          block(-0.2, 0, 0, 7, 0, 2.5),
          block(-0.2, 7, 5, 7.2, 0, 2.5),
          block(5, 0, 5.2, 7.2, 0, 2.5),
          block(-3.2, -0.3, 5.2, 0, 0, 4),
          block(-3.2, -4, -3, -0.3, 0, 4),
          block(5, -4, 5.2, -0.3, 0, 4),
          block(-3.2, -4.2, 5.2, -4, 0, 4),
          block(-3, 0, -0.2, 3, 2.3, 2.4),
        ],
        "#ffffff"
      ),
      solid: true,
    }
    const rooms = [room("low", 0, 0, 5, 7), room("high", -3, -4, 5, -0.3)]
    for (const known of [rooms, rooms.slice(0, 1)]) {
      const level = { h: 2.5, rooms: known, openings: [] }
      const tops = facadeTops([shell], [], facadesOf([shell], level))
      const left = tops.find((t) => t.out[0] === -1)!
      const low = left.parts.flatMap((p) =>
        Array.from({ length: p.position.length / 3 }, (_, i) => [
          ...p.position.subarray(3 * i, 3 * i + 3),
        ])
      )
      const near = low.filter((v) => v[0] > -1)
      expect(Math.max(...near.map((v) => v[1]))).toBeCloseTo(2.5)
      expect(Math.min(...near.map((v) => v[0]))).toBeCloseTo(-0.2, 1)
      // The room out of the plan has its wall too.
      expect(low.some((v) => v[0] < -3 && v[1] > 3.9)).toBe(true)
      // The wall of the corner would hide the low home.
      const front = tops.find((t) => t.out[1] === 1)!
      expect(spanOf(front.parts).min.z).toBeGreaterThan(6)
    }
  })

  it("has no slot where a wall goes a little further out", () => {
    // Two rooms with a partition between them; the front of the second is 0.6 m further.
    const shell: Part = {
      ...blocks(
        [
          block(-0.3, -0.3, 8.45, 0),
          block(-0.3, 0, 0, 4.3),
          block(0, 4, 4.15, 4.3),
          block(4, 0, 4.15, 4.9),
          block(8.15, 0, 8.45, 4.9),
          block(4.15, 4.6, 8.15, 4.9),
        ],
        "#ffffff"
      ),
      solid: true,
    }
    const rooms = [room("a", 0, 0, 4, 4), room("b", 4.15, 0, 8.15, 4.6)]
    const found = facadesOf([shell], { h: 2.5, rooms, openings: [] })
    const front = facadeTops([shell], [], found).find((t) => t.out[1] === 1)!
    // Seen from before, at mid-height, nothing goes through.
    const ray = new THREE.Raycaster()
    const g = new THREE.Group()
    for (const p of front.parts) {
      const geometry = new THREE.BufferGeometry()
      geometry.setAttribute(
        "position",
        new THREE.BufferAttribute(p.position, 3)
      )
      g.add(
        new THREE.Mesh(
          geometry,
          new THREE.MeshBasicMaterial({ side: THREE.DoubleSide })
        )
      )
    }
    for (let x = 3.9; x < 4.3; x += 0.013) {
      ray.set(new THREE.Vector3(x, 2, 10), new THREE.Vector3(0, 0, -1))
      expect(ray.intersectObject(g).length, `${x}`).toBeGreaterThan(0)
    }
    // Nor from the side, between the two.
    for (let z = 4.02; z < 4.9; z += 0.05) {
      ray.set(new THREE.Vector3(5, 2, z), new THREE.Vector3(-1, 0, 0))
      const at = ray.intersectObject(g).map((x) => x.point.x)
      expect(Math.max(...at), `${z}`).toBeGreaterThan(4.1)
    }
    // The partition is still cut.
    expect(spanOf(front.parts).min.z).toBeGreaterThan(3.9)
  })

  it("is not looked for between two rooms open to the outside", () => {
    // A closed home, then a garage and a carport without a front.
    const shell = blocks(
      [
        block(-0.2, -0.2, 8.2, 0),
        block(-0.2, 0, 0, 4),
        block(4, 0, 4.2, 4),
        block(8, 0, 8.2, 4),
        block(4, 1.9, 8, 2),
        block(-0.2, 4, 8.2, 4.2),
        block(-0.2, 4, 0, 8),
        block(4, 4, 4.2, 8),
      ],
      "#ffffff"
    )
    const rooms = [
      room("a", 0, 0, 4, 4),
      room("b", 4.2, 0, 8, 1.9),
      room("c", 4.2, 2, 8, 4),
      room("garage", 0, 4.2, 4, 8),
      room("carport", 4.2, 4.2, 8, 8, true),
    ]
    for (const out of [true, undefined]) {
      const some = rooms.map((r) => (r.id === "carport" ? { ...r, out } : r))
      const found = facadesOf([shell], { h: 2.5, rooms: some, openings: [] })
      const into = found.filter(
        (f) => f.a[1] > 4.1 && f.b[1] > 4.1 && f.out[0] === -1 && f.a[0] > 4
      )
      expect(into).toEqual([])
      expect(found.some((f) => f.out[0] === -1 && f.a[0] === 0)).toBe(true)
      // Nor towards the home, at the end of the wall between two of its rooms.
      const back = found.filter((f) => f.out[1] === -1 && f.a[1] > 4.1)
      expect(back).toEqual([])
    }
  })
})

describe("what goes down with the walls", () => {
  const piece = (x: number, z: number, y0: number, y1: number, size = 0.4) => ({
    min: new THREE.Vector3(x, y0, z),
    max: new THREE.Vector3(x + size, y1, z + size),
  })
  const of = (...all: Parameters<typeof descents>[0]) =>
    descents(all, facades, 2.5)

  it("is what stands on the ground, not what hangs from the ceiling", () => {
    const down = { out: null, gone: false }
    expect(
      of(
        piece(2, 2, 0, 0.75, 1),
        piece(2.2, 2.2, 1.1, 2.4),
        piece(2.2, 2.2, 2, 2.4),
        piece(1, 2, 0, 2),
        { ...piece(1, 5, 0, 2.5), outdoors: true },
        // A mirror on a partition.
        piece(3.5, 1, 1, 2.05)
      )
    ).toEqual([null, null, null, down, null, down])
  })

  it("takes what is on top of it, with the wall it is against", () => {
    const out = [0, -1]
    expect(
      of(
        piece(1, 0.05, 2, 2.3, 0.2),
        piece(1, 0.05, 0, 2),
        piece(1, 0, 1.6, 2.2)
      )
    ).toEqual([
      { out, gone: true },
      { out, gone: false },
      { out, gone: true },
    ])
  })
})

describe("the furniture of an imported floor", () => {
  it("stands with the wall it is against, not across a room", () => {
    expect(against(rectangle(1, 0.05, 3, 0.6), facades)).toEqual([0, -1])
    expect(against(rectangle(1, 0.05, 1.1, 2), facades)).toBeNull()
    expect(against(rectangle(3.4, 1.5, 3.95, 2.5), facades)).toBeNull()
  })

  it("goes down to the cut without losing its order", () => {
    expect(lowered(1)).toBe(1)
    expect(lowered(2.4)).toBeGreaterThan(lowered(2))
    expect(lowered(2.4)).toBeLessThan(CUT + 0.01)
  })
})
