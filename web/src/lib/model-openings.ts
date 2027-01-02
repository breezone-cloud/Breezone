import {
  inside,
  newId,
  normalize,
  openingHolds,
  round,
  wallsOf,
  type PlanLevel,
  type PlanOpening,
  type PlanRoom,
  type Point,
} from "@/lib/home-plan"
import { eachTriangle, filled, type Grid, type Part } from "@/lib/model-import"

// Finds the windows of an imported floor: the glass of its walls or, when the outer ones have none,
// their holes.

/** What lets the light through, flat along a wall: `ax` 0 from left to right, 1 from back to front. */
type Pane = {
  ax: 0 | 1
  at: [number, number]
  a: number
  b: number
  y0: number
  y1: number
}

/** The panes of a window are not further apart than its frame is wide. */
const FRAME = 0.25
/** Narrower between two rooms, it is the glass of a door. */
const DOOR = 1
/** How far from the edge of a room the glass of its wall may be. */
const THICK = 0.6

/** `narrow`: the glass of the doors between two rooms too. */
export function windowsOf(
  shell: Part[],
  drawn: PlanRoom[],
  narrow = false
): PlanOpening[] {
  const rooms = normalize(drawn.filter((r) => !r.out))
  const glass = joined(glassOf(shell))
  const outer = fitted(glass, rooms)
  return [
    ...(outer.length
      ? outer
      : fitted(joined(holesOf(shell, rooms)), rooms, { door: 1.2 })),
    // A balcony or a veranda may be drawn as a room.
    ...fitted(glass, rooms, { between: true, narrow }),
  ]
}

const samePlace = (k: PlanOpening, o: PlanOpening) =>
  k.kind !== "gap" &&
  k.axis === o.axis &&
  Math.abs(k.at + (k.off ?? 0) - o.at - (o.off ?? 0)) < THICK &&
  k.from < o.from + o.w &&
  o.from < k.from + k.w

/** Those found where the plan has no door nor window yet. */
export const missingWindows = (found: PlanOpening[], known: PlanOpening[]) =>
  found.filter((o) => !known.some((k) => samePlace(k, o)))

/** A window drawn on the plan, that the model does not have. */
const drawnOn = (o: PlanOpening) => o.kind === "window" && o.off === undefined

/** Those of the model the plan does not know, even when one was drawn over them. */
export const unknownWindows = (found: PlanOpening[], known: PlanOpening[]) =>
  missingWindows(
    found,
    known.filter((k) => !drawnOn(k))
  )

/** A floor that knows these windows of its model: nothing is built again for them. */
export function withWindows(l: PlanLevel, found: PlanOpening[]): PlanLevel {
  const over = (k: PlanOpening) =>
    drawnOn(k) && found.some((o) => samePlace(k, o))
  return {
    ...l,
    openings: [...l.openings.filter((k) => !over(k)), ...found],
    ...(l.built && {
      built: {
        ...l.built,
        openings: [
          ...l.built.openings,
          ...missingWindows(found, l.built.openings),
        ],
      },
    }),
  }
}

/** The one a point of the plan is on. */
export function windowAt(windows: PlanOpening[], p: Point) {
  const far = (o: PlanOpening) =>
    Math.abs((o.axis === "x" ? p[1] : p[0]) - o.at - (o.off ?? 0))
  return windows
    .filter((o) => {
      const along = o.axis === "x" ? p[0] : p[1]
      return along > o.from - 0.1 && along < o.from + o.w + 0.1 && far(o) < 0.5
    })
    .sort((a, b) => far(a) - far(b))[0]
}

function glassOf(shell: Part[]): Pane[] {
  const panes = new Map<string, Pane>()
  eachTriangle(
    shell.filter((p) => p.opacity < 0.9),
    ({ a, b, c, normal }) => {
      const ax = Math.abs(normal.z) > 0.98 ? 0 : 1
      if (ax && Math.abs(normal.x) < 0.98) return
      const along = [a, b, c].map((p) => (ax ? p.z : p.x))
      const at = ax ? a.x : a.z
      const pane: Pane = {
        ax,
        at: [at, at],
        a: Math.min(...along),
        b: Math.max(...along),
        y0: Math.min(a.y, b.y, c.y),
        y1: Math.max(a.y, b.y, c.y),
      }
      // The edge of a pane is not one.
      if (pane.b - pane.a < 0.05 || pane.y1 - pane.y0 < 0.05) return
      const { a: from, b: to, y0, y1 } = pane
      panes.set([ax, at, from, to, y0, y1].map((v) => round(v)).join(), pane)
    }
  )
  return [...panes.values()]
}

const CELL = 0.05

/** The holes that a wall closes on both sides and over them. */
function holesOf(shell: Part[], rooms: PlanRoom[]): Pane[] {
  const solid = shell.filter((p) => p.opacity >= 0.9)
  const found: Pane[] = []
  for (const s of wallsOf(rooms).flatMap((w) => w.segs)) {
    const out = outward(rooms, s.ax, s.c, (s.a + s.b) / 2)
    if (!out || s.b - s.a < 0.5) continue
    const wall: number[] = []
    let top = 0
    eachTriangle(solid, ({ a, b, c, normal }) => {
      if (Math.abs(s.ax ? normal.x : normal.z) < 0.98) return
      const off = ((s.ax ? a.x : a.z) - s.c) * out
      if (off < -0.1 || off > THICK) return
      for (const p of [a, b, c]) {
        wall.push(s.ax ? p.z : p.x, 0, p.y)
        top = Math.max(top, p.y)
      }
    })
    const g: Grid = {
      x0: s.a,
      y0: 0,
      w: Math.floor((s.b - s.a) / CELL),
      h: Math.floor(Math.min(top, 3) / CELL),
      cell: CELL,
    }
    if (g.h < 10) continue
    const mask = filled(new Float32Array(wall), g)
    for (let i = 0; i < mask.length; i++) {
      if (mask[i]) continue
      mask[i] = 1
      const todo = [i]
      let [x0, x1, y0, y1, cells] = [g.w, 0, g.h, 0, 0]
      while (todo.length) {
        const k = todo.pop()!
        const [x, y] = [k % g.w, Math.floor(k / g.w)]
        cells++
        x0 = Math.min(x0, x)
        x1 = Math.max(x1, x)
        y0 = Math.min(y0, y)
        y1 = Math.max(y1, y)
        for (const [n, ok] of [
          [k - 1, x > 0],
          [k + 1, x < g.w - 1],
          [k - g.w, y > 0],
          [k + g.w, y < g.h - 1],
        ] as const)
          if (ok && !mask[n]) {
            mask[n] = 1
            todo.push(n)
          }
      }
      const open = x0 === 0 || x1 === g.w - 1 || y1 === g.h - 1
      if (open || cells < 0.6 * (x1 - x0 + 1) * (y1 - y0 + 1)) continue
      const at = s.c + out * 0.1
      found.push({
        ax: s.ax,
        at: [at, at],
        a: s.a + x0 * CELL,
        b: s.a + (x1 + 1) * CELL,
        y0: y0 * CELL,
        y1: (y1 + 1) * CELL,
      })
    }
  }
  return found
}

/** The panes of one window together. */
function joined(panes: Pane[]): Pane[] {
  const found: Pane[] = []
  for (let p of panes) {
    for (let i = 0; i < found.length; i++) {
      const q = found[i]
      if (
        q.ax !== p.ax ||
        q.at[0] > p.at[1] + FRAME ||
        p.at[0] > q.at[1] + FRAME ||
        q.a > p.b + FRAME ||
        p.a > q.b + FRAME ||
        q.y0 > p.y1 + FRAME ||
        p.y0 > q.y1 + FRAME
      )
        continue
      p = {
        ax: p.ax,
        at: [Math.min(p.at[0], q.at[0]), Math.max(p.at[1], q.at[1])],
        a: Math.min(p.a, q.a),
        b: Math.max(p.b, q.b),
        y0: Math.min(p.y0, q.y0),
        y1: Math.max(p.y1, q.y1),
      }
      // Larger, it may reach those already seen.
      found.splice(i, 1)
      i = -1
    }
    found.push(p)
  }
  return found
}

/** On which side of a wall the outside is; 0: rooms on both sides, or on none. */
function outward(rooms: PlanRoom[], ax: 0 | 1, at: number, along: number) {
  const has = (side: number) =>
    [0.15, 0.3, 0.45, THICK].some((d) => {
      const p = at + side * d
      const q: Point = ax ? [p, along] : [along, p]
      return rooms.some((r) => inside(r.poly, q))
    })
  const [before, after] = [has(-1), has(1)]
  return before === after ? 0 : before ? 1 : -1
}

/** Within a wall between two rooms, unlike the glass of a shower. */
function parts(rooms: PlanRoom[], ax: 0 | 1, at: number, along: number) {
  const roomAt = (p: number) =>
    rooms.find((r) => inside(r.poly, ax ? [p, along] : [along, p]))
  const beside = (side: number) =>
    [0.15, 0.3, 0.45, THICK].map((d) => roomAt(at + side * d)).find(Boolean)
  const [before, after] = [beside(-1), beside(1)]
  const held = roomAt(at - 0.1)
  return (
    !!before &&
    !!after &&
    before !== after &&
    !(held && held === roomAt(at + 0.1))
  )
}

/**
 * The panes in the outer walls, or in those `between` two rooms; `door`: narrower ones down to the
 * floor are left out.
 */
function fitted(
  panes: Pane[],
  rooms: PlanRoom[],
  { door = 0, between = false, narrow = false } = {}
): PlanOpening[] {
  const segs = wallsOf(rooms).flatMap((w) => w.segs)
  const found: PlanOpening[] = []
  for (const p of panes.sort((p, q) => p.a - q.a)) {
    const [w, h] = [p.b - p.a, p.y1 - p.y0]
    const full = p.y0 < 0.35
    if (w * h < 0.15 || p.y1 < 1.2 || (full && w < door)) continue
    if (between && !narrow && w < DOOR) continue
    const at = (p.at[0] + p.at[1]) / 2
    const along = (p.a + p.b) / 2
    const out = between ? 0 : outward(rooms, p.ax, at, along)
    if (between ? !parts(rooms, p.ax, at, along) : !out) continue
    const own = (s: (typeof segs)[number]) =>
      Math.min(s.b, p.b) - Math.max(s.a, p.a)
    const off = (s: (typeof segs)[number]) =>
      between ? Math.abs(at - s.c) : (at - s.c) * out
    const [wall] = segs
      .filter(
        (s) =>
          s.ax === p.ax && off(s) > -0.1 && off(s) < THICK && own(s) > w * 0.6
      )
      .sort((s, t) => Math.abs(off(s)) - Math.abs(off(t)))
    if (!wall) continue
    // With its frame.
    const from = round(Math.max(wall.a, p.a - 0.05))
    const o: PlanOpening = {
      id: newId("o"),
      kind: "window",
      axis: p.ax ? "y" : "x",
      at: wall.c,
      from,
      w: round(Math.min(wall.b, p.b + 0.05) - from),
      ...(full && { full }),
      sill: round(Math.max(0, p.y0)),
      top: round(p.y1),
      off: round(at - wall.c),
    }
    if (o.w >= 0.2 && openingHolds(rooms, o)) found.push(o)
  }
  return found
}

/** Those of an imported floor moved on the plan, where its rooms still have their wall. */
export function movedWindows(
  windows: PlanOpening[],
  x: number,
  y: number,
  drawn: PlanRoom[]
): PlanOpening[] {
  const rooms = normalize(drawn.filter((r) => !r.out))
  return windows
    .map((o) => {
      const [along, across] = o.axis === "x" ? [x, y] : [y, x]
      return { ...o, from: round(o.from + along), at: round(o.at + across) }
    })
    .filter((o) => openingHolds(rooms, o))
}
