/** The mesh a gateway tells (`network.mesh@1`): identifiers only, the names are those of the devices. */
export type MeshNode = {
  id: string
  ref?: string | null
  role: "hub" | "router" | "end"
  network?: string
  online: boolean
  /** A hub's own name, as it announces itself (a Thread border router: « SLZB-MR1U »). */
  label?: string
  /** The number of its Thread network, for a border router when there are several. */
  group?: number
  /** A border router of the Thread network chosen for Matter. */
  matter?: boolean
}
export type MeshLink = { source: string; target: string; strength?: string }

/** A node, how deep it is from a hub, and the node and link it is reached through. */
export type Placed = {
  node: MeshNode
  depth: number
  parent?: string
  link?: MeshLink
}

const RANK: Record<string, number> = { strong: 3, medium: 2, weak: 1 }

/** The nodes as a tree from the hubs, strongest links first; those no link reaches come last, at depth -1. */
export function meshTree(nodes: MeshNode[], links: MeshLink[]): Placed[] {
  const byId = new Map(nodes.map((n) => [n.id, n]))
  const sorted = [...links].sort(
    (a, b) => (RANK[b.strength ?? ""] ?? 0) - (RANK[a.strength ?? ""] ?? 0)
  )
  const placed = new Map<string, Placed>()
  let level = nodes.filter((n) => n.role === "hub")
  level.forEach((node) => placed.set(node.id, { node, depth: 0 }))
  for (let depth = 1; level.length > 0; depth++) {
    const from = new Set(level.map((n) => n.id))
    level = []
    for (const link of sorted) {
      for (const [parent, child] of [
        [link.source, link.target],
        [link.target, link.source],
      ]) {
        const node = byId.get(child)
        if (!node || !from.has(parent) || placed.has(child)) continue
        placed.set(child, { node, depth, parent, link })
        level.push(node)
      }
    }
  }
  // Depth first, so that a list shows each node under the one it goes through.
  const out: Placed[] = []
  const walk = (p: Placed) => {
    out.push(p)
    for (const c of placed.values()) if (c.parent === p.node.id) walk(c)
  }
  for (const p of placed.values()) if (p.depth === 0) walk(p)
  for (const node of nodes)
    if (!placed.has(node.id)) out.push({ node, depth: -1 })
  return out
}

/** A part of the map: a Thread network (its border routers and what hangs from them), or the rest. */
export type MeshPart = { group?: number; matter: boolean; placed: Placed[] }

/**
 * The tree split by Thread network, each node with the hub it hangs from, the network of Matter
 * first and the rest last; one part when there is one network.
 */
export function meshParts(tree: Placed[]): MeshPart[] {
  const byId = new Map(tree.map((p) => [p.node.id, p]))
  const rootOf = (p: Placed) => {
    let at = p
    for (let i = 0; at.parent && i < tree.length; i++) {
      const up = byId.get(at.parent)
      if (!up) break
      at = up
    }
    return at
  }
  const groups = new Set(
    tree.map((p) => p.node.group).filter((g) => g !== undefined)
  )
  if (groups.size <= 1) return [{ matter: false, placed: tree }]
  const parts = new Map<number | undefined, MeshPart>()
  for (const p of tree) {
    const root = p.depth < 0 ? undefined : rootOf(p)
    const group = root?.node.group
    const part = parts.get(group) ?? { group, matter: false, placed: [] }
    part.matter ||= !!root?.node.matter
    part.placed.push(p)
    parts.set(group, part)
  }
  return [...parts.values()].sort(
    (a, b) =>
      Number(b.matter) - Number(a.matter) ||
      (a.group ?? Infinity) - (b.group ?? Infinity)
  )
}
