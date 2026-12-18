import { describe, expect, it } from "vitest"
import { meshParts, meshTree, type MeshNode } from "./network"

const node = (id: string, role: MeshNode["role"] = "end"): MeshNode => ({
  id,
  role,
  online: true,
})

describe("meshTree", () => {
  it("puts each node under the best link towards a hub", () => {
    const nodes = [node("c", "hub"), node("p", "router"), node("s"), node("x")]
    const tree = meshTree(nodes, [
      { source: "c", target: "p", strength: "strong" },
      { source: "s", target: "c", strength: "weak" },
      { source: "s", target: "p", strength: "strong" },
    ])
    expect(tree.map((p) => [p.node.id, p.depth, p.parent])).toEqual([
      ["c", 0, undefined],
      ["p", 1, "c"],
      ["s", 1, "c"],
      ["x", -1, undefined],
    ])
  })

  it("keeps every node when there is no hub", () => {
    expect(meshTree([node("a")], []).map((p) => p.depth)).toEqual([-1])
  })
})

describe("meshParts", () => {
  const hub = (id: string, group?: number, matter?: boolean): MeshNode => ({
    id,
    role: "hub",
    network: "thread",
    online: true,
    group,
    matter,
  })
  const end = (id: string): MeshNode => ({ id, role: "end", online: true })

  it("keeps one part for one network", () => {
    const tree = meshTree(
      [hub("a", 1), end("x")],
      [{ source: "a", target: "x" }]
    )
    expect(meshParts(tree)).toHaveLength(1)
  })

  it("splits the Thread networks, the one of Matter first, the rest last", () => {
    const nodes = [
      hub("nest1", 1),
      hub("nest2", 1),
      hub("slzb", 2, true),
      end("lamp"),
      end("lost"),
    ]
    const tree = meshTree(nodes, [{ source: "slzb", target: "lamp" }])
    const parts = meshParts(tree)
    expect(
      parts.map((p) => [p.group, p.matter, p.placed.map((x) => x.node.id)])
    ).toEqual([
      [2, true, ["slzb", "lamp"]],
      [1, false, ["nest1", "nest2"]],
      [undefined, false, ["lost"]],
    ])
  })
})
