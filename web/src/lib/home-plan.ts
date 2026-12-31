// The plan of the home (`home_plan` on the server): its model, and the geometry its views and its
// editors share. Lengths in metres, angles in degrees, clockwise.

export type Point = [number, number]

export type PlanItem = {
  id: string
  /** A model of the catalogue (`FURNITURE`). */
  kind: string
  x: number
  y: number
  rot: number
  /** Width, height and depth over those of the model. */
  scale?: [number, number, number]
  /** The device whose state it shows. */
  device_id?: number
  /** Where the light of this lamp goes (`itemAims`); none: all around. */
  aim?: string
}

export type Cover = "roof" | "terrace" | "open"
export type FloorKind = "wood" | "tile" | "concrete" | "deck" | "grass"

export type PlanRoom = {
  id: string
  name: string
  /** The room of Breezone it is. */
  room_id?: number
  poly: Point[]
  /** Without walls: a terrace, a garden. */
  out?: boolean
  floor?: FloorKind
  /** Over its part the floor above does not cover. */
  cover: Cover
}

export type PlanOpening = {
  id: string
  /** "gap": no wall at all there, from the floor to the ceiling. */
  kind: "door" | "window" | "gate" | "gap"
  /** "x": its wall goes from left to right, "y": from back to front. */
  axis: "x" | "y"
  /** Where its wall is, on the other axis. */
  at: number
  from: number
  w: number
  full?: boolean
  hinge?: boolean
  flip?: boolean
  /** A door that slides into its wall. */
  slide?: boolean
  /** Its own heights over the floor, and how far it is from the line of its wall, when measured. */
  sill?: number
  top?: number
  off?: number
}

/** A picture of the plan of a floor, laid in the frame of its building: its middle, its size before
 * it is turned. */
export type PlanImage = {
  id: string
  x: number
  y: number
  w: number
  d: number
  rot: number
  /** Mirrored, left to right, before it is turned. */
  flip?: boolean
}

export type PlanLevel = {
  id: string
  name: string
  h: number
  /** How thick its floor is. */
  slab: number
  rooms: PlanRoom[]
  openings: PlanOpening[]
  items: PlanItem[]
  /** Its 3D model, shown instead of the walls its rooms draw. */
  model?: string
  /** The outlines and the openings its model was made with, once a wall is changed: the model is
   * drawn again where the rooms differ. */
  built?: {
    rooms: Point[][]
    openings: PlanOpening[]
    /** What was rubbed out of the model, down to its floor: x0, y0, x1, y1. */
    erased?: [number, number, number, number][]
  }
  /** What its rooms are traced over. */
  image?: PlanImage
}

export type PlanBuilding = {
  id: string
  name: string
  /** The origin of its frame, on the land. */
  x: number
  y: number
  rot: number
  roof: "flat" | "gable"
  /** The floor on the ground, in `levels`. */
  ground: number
  /** From the lowest to the highest. */
  levels: PlanLevel[]
}

export type PlacedDevice = {
  device_id: number
  /** Its floor; none: on the land. */
  level?: string
  x: number
  y: number
  h: number
  rot: number
  look?: string
  /** Where its air or its light goes; none: as its look does by itself. */
  aim?: string
}

export type HomePlan = {
  version: 1
  site: { w: number; d: number; north: number; items: PlanItem[] }
  buildings: PlanBuilding[]
  devices: PlacedDevice[]
}

export type HomePlanView = {
  /** None: not drawn yet, or `unreadable`. */
  plan: HomePlan | null
  /** Drawn by a newer version of the server: neither shown nor replaced. */
  unreadable: boolean
  revision: number
  can_edit: boolean
  /** The home in one file, for the mobile app: the id of the file and what it shows (`sceneKey`). */
  scene?: { model: string; key: string }
}

/** Something the sender of a proposal is not sure of. */
export type PlanNote = {
  text: string
  /** The placed device, or the room of the plan, it is about. */
  device_id?: number
  room?: string
}

/** A plan an assistant sent, kept apart until it is accepted. */
export type HomeProposal = {
  id: number
  plan: HomePlan
  notes: PlanNote[]
  from: string
  sent_at: number
  /** The plan was changed since it was made. */
  outdated: boolean
}

export type Box = { x0: number; y0: number; x1: number; y1: number }

let seed = 0
/** An id not used yet in a plan: the server refuses one used twice. */
export const newId = (kind: string) =>
  `${kind}${Date.now().toString(36)}${(seed++).toString(36)}`

export const round = (v: number, step = 0.01) =>
  Math.round(Math.round(v / step) * step * 1000) / 1000

export const turn = (deg: number) => ((deg % 360) + 360) % 360

export const edges = (poly: Point[]): [Point, Point][] =>
  poly.map((p, i) => [p, poly[(i + 1) % poly.length]])

const signedArea = (poly: Point[]) =>
  edges(poly).reduce((s, [a, b]) => s + a[0] * b[1] - b[0] * a[1], 0) / 2

export const area = (poly: Point[]) => Math.abs(signedArea(poly))

export function inside(poly: Point[], [x, y]: Point) {
  let hit = false
  for (const [[ax, ay], [bx, by]] of edges(poly))
    if (ay > y !== by > y && x < ((bx - ax) * (y - ay)) / (by - ay) + ax)
      hit = !hit
  return hit
}

/** What the points span; none without a point. */
export function boxOf(points: Point[]): Box | null {
  if (!points.length) return null
  const xs = points.map((p) => p[0])
  const ys = points.map((p) => p[1])
  return {
    x0: Math.min(...xs),
    y0: Math.min(...ys),
    x1: Math.max(...xs),
    y1: Math.max(...ys),
  }
}

/** Where to write the name of a room: its middle, or the middle of its widest part. */
export function middle(poly: Point[]): Point {
  const b = boxOf(poly)!
  const c: Point = [(b.x0 + b.x1) / 2, (b.y0 + b.y1) / 2]
  if (inside(poly, c)) return c
  let best: { p: Point; w: number } = { p: poly[0], w: -1 }
  for (const k of [0.25, 0.5, 0.75]) {
    const y = b.y0 + (b.y1 - b.y0) * k
    const xs = edges(poly)
      .filter(([p, q]) => p[1] > y !== q[1] > y)
      .map(([p, q]) => p[0] + ((q[0] - p[0]) * (y - p[1])) / (q[1] - p[1]))
      .sort((p, q) => p - q)
    for (let i = 0; i + 1 < xs.length; i += 2)
      if (xs[i + 1] - xs[i] > best.w)
        best = { p: [(xs[i] + xs[i + 1]) / 2, y], w: xs[i + 1] - xs[i] }
  }
  return best.p
}

export const indoor = (l: PlanLevel) => l.rooms.filter((r) => !r.out)

/** The footprint of a floor, without its terraces. */
export const levelBox = (l: PlanLevel) =>
  boxOf(indoor(l).flatMap((r) => r.poly))

/** What a building stands on: its ground floor, or the nearest floor that is drawn. */
export function buildingBox(b: PlanBuilding): Box {
  const order = [...b.levels.keys()].sort(
    (i, j) => Math.abs(i - b.ground) - Math.abs(j - b.ground)
  )
  for (const i of order) {
    const box = levelBox(b.levels[i])
    if (box) return box
  }
  return { x0: 0, y0: 0, x1: 6, y1: 4 }
}

/** The height of the floor of each level, 0 on the ground. */
export function altitudes(b: PlanBuilding): number[] {
  const z = b.levels.map(() => 0)
  for (let i = b.ground + 1; i < z.length; i++)
    z[i] = z[i - 1] + b.levels[i - 1].h + b.levels[i].slab
  for (let i = b.ground - 1; i >= 0; i--)
    z[i] = z[i + 1] - b.levels[i + 1].slab - b.levels[i].h
  return z.map((v) => round(v))
}

/** A point of a building, on the land. */
export function toSite(b: PlanBuilding, [x, y]: Point): Point {
  const a = (b.rot * Math.PI) / 180
  return [
    b.x + x * Math.cos(a) - y * Math.sin(a),
    b.y + x * Math.sin(a) + y * Math.cos(a),
  ]
}

const centreOf = (b: PlanBuilding): Point => {
  const f = buildingBox(b)
  return [(f.x0 + f.x1) / 2, (f.y0 + f.y1) / 2]
}

/** The middle of a building on the land. */
export const buildingCentre = (b: PlanBuilding) => toSite(b, centreOf(b))

/** The building with its middle there, turned so. */
export function stand(
  b: PlanBuilding,
  [x, y]: Point,
  rot = b.rot
): PlanBuilding {
  const at = toSite({ ...b, x: 0, y: 0, rot }, centreOf(b))
  return { ...b, x: round(x - at[0]), y: round(y - at[1]), rot: turn(rot) }
}

/** A part of the building is out of the land. */
export function spills(b: PlanBuilding, site: HomePlan["site"]) {
  const f = buildingBox(b)
  const corners: Point[] = [
    [f.x0, f.y0],
    [f.x1, f.y0],
    [f.x1, f.y1],
    [f.x0, f.y1],
  ]
  return corners
    .map((p) => toSite(b, p))
    .some(
      ([x, y]) =>
        x < -0.01 || y < -0.01 || x > site.w + 0.01 || y > site.d + 0.01
    )
}

/** Where the front of a building looks, from 0 (north) to 7 (north-west), by eighths of a turn. */
export const facing = (rot: number, north: number) =>
  Math.round(turn(180 + rot - north) / 45) % 8

export const levelOf = (plan: HomePlan, id: string | undefined) => {
  for (const building of plan.buildings) {
    const level = building.levels.find((l) => l.id === id)
    if (level) return { building, level }
  }
  return null
}

/** The room of a floor at this point: an indoor one first. */
export const roomAt = (l: PlanLevel, p: Point) =>
  l.rooms.find((r) => !r.out && inside(r.poly, p)) ??
  l.rooms.find((r) => inside(r.poly, p)) ??
  null

/** The plan with this building changed. */
export const withBuilding = (
  plan: HomePlan,
  id: string,
  change: (b: PlanBuilding) => PlanBuilding
): HomePlan => ({
  ...plan,
  buildings: plan.buildings.map((b) => (b.id === id ? change(b) : b)),
})

/** The plan with this floor changed. */
export const withLevel = (
  plan: HomePlan,
  id: string,
  change: (l: PlanLevel) => PlanLevel
): HomePlan => ({
  ...plan,
  buildings: plan.buildings.map((b) =>
    b.levels.some((l) => l.id === id)
      ? { ...b, levels: b.levels.map((l) => (l.id === id ? change(l) : l)) }
      : b
  ),
})

/** The plan without devices on floors that are gone. */
export function tidy(plan: HomePlan): HomePlan {
  const levels = new Set(
    plan.buildings.flatMap((b) => b.levels.map((l) => l.id))
  )
  const devices = plan.devices.filter((d) => !d.level || levels.has(d.level))
  return devices.length === plan.devices.length ? plan : { ...plan, devices }
}

export const rectangle = (
  x0: number,
  y0: number,
  x1: number,
  y1: number
): Point[] => [
  [x0, y0],
  [x1, y0],
  [x1, y1],
  [x0, y1],
]

export function newLevel(name: string, rooms: PlanRoom[] = []): PlanLevel {
  return {
    id: newId("l"),
    name,
    h: 2.5,
    slab: 0.2,
    rooms,
    openings: [],
    items: [],
  }
}

/** A building of one room, its middle at this point of the land. */
export function newBuilding(
  name: string,
  words: { level: string; room: string },
  at: Point,
  w = 6,
  d = 4
): PlanBuilding {
  const level = newLevel(words.level, [
    {
      id: newId("r"),
      name: words.room,
      poly: rectangle(0, 0, w, d),
      cover: "roof",
    },
  ])
  level.openings.push({
    id: newId("o"),
    kind: "door",
    axis: "x",
    at: d,
    from: round(w / 2 - 0.45),
    w: 0.9,
  })
  return stand(
    {
      id: newId("b"),
      name,
      x: 0,
      y: 0,
      rot: 0,
      roof: "flat",
      ground: 0,
      levels: [level],
    },
    at
  )
}

// ---------- The walls ----------
// They come from the outlines of the rooms: a wall two rooms share moves for both. A wall is a run
// of aligned segments, stopped by the cuts.

export type Cut = { ax: 0 | 1; c: number; at: number }
type Segment = {
  /** 0: from left to right, 1: from back to front. */
  ax: 0 | 1
  /** Where it is, on the other axis. */
  c: number
  a: number
  b: number
  rooms: PlanRoom[]
}
export type Wall = Segment & { segs: Segment[] }

const same = (p: Point, q: Point) => p[0] === q[0] && p[1] === q[1]

const between = (p: Point, a: Point, b: Point) =>
  Math.abs((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) <
    1e-6 &&
  (p[0] - a[0]) * (p[0] - b[0]) + (p[1] - a[1]) * (p[1] - b[1]) < -1e-9

/** The outlines without useless points, each given the corners of the others that are on its edges. */
export function normalize(rooms: PlanRoom[]): PlanRoom[] {
  const clean = rooms
    .map((r) => {
      let q = r.poly.map(([x, y]): Point => [round(x), round(y)])
      let n: number
      do {
        n = q.length
        q = q.filter((p, i) => !same(p, q[(i + 1) % q.length]))
        q = q.filter((p, i) => {
          const a = q.at(i - 1)!
          const b = q[(i + 1) % q.length]
          return (
            Math.abs(
              (p[0] - a[0]) * (b[1] - p[1]) - (p[1] - a[1]) * (b[0] - p[0])
            ) > 1e-6
          )
        })
      } while (q.length < n)
      return { ...r, poly: signedArea(q) < 0 ? q.reverse() : q }
    })
    .filter((r) => r.poly.length > 2)
  const all = clean.flatMap((r) => r.poly)
  return clean.map((r) => ({
    ...r,
    poly: edges(r.poly).flatMap(([a, b]) => {
      const far = (p: Point) => Math.hypot(p[0] - a[0], p[1] - a[1])
      return [
        a,
        ...all
          .filter((p) => between(p, a, b))
          .sort((p, q) => far(p) - far(q))
          .filter((p, i, l) => !i || !same(p, l[i - 1])),
      ]
    }),
  }))
}

/** The straight walls of normalized rooms. */
export function wallsOf(rooms: PlanRoom[], cuts: Cut[] = []): Wall[] {
  const segments = new Map<string, Segment>()
  for (const r of rooms)
    for (const [p, q] of edges(r.poly)) {
      const ax = p[1] === q[1] ? 0 : p[0] === q[0] ? 1 : null
      if (ax === null) continue
      const s: Segment = {
        ax,
        c: p[1 - ax],
        a: Math.min(p[ax], q[ax]),
        b: Math.max(p[ax], q[ax]),
        rooms: [r],
      }
      const key = [ax, s.c, s.a, s.b].join()
      const known = segments.get(key)
      if (known) known.rooms.push(r)
      else segments.set(key, s)
    }
  const walls: Wall[] = []
  for (const s of [...segments.values()].sort(
    (x, y) => x.ax - y.ax || x.c - y.c || x.a - y.a
  )) {
    const last = walls.at(-1)
    const cut = cuts.some((k) => k.ax === s.ax && k.c === s.c && k.at === s.a)
    if (last && last.ax === s.ax && last.c === s.c && last.b === s.a && !cut) {
      last.b = s.b
      last.segs.push(s)
      for (const r of s.rooms) if (!last.rooms.includes(r)) last.rooms.push(r)
    } else walls.push({ ...s, rooms: [...s.rooms], segs: [s] })
  }
  return walls
}

/** The walls that go neither from left to right nor from back to front. */
export function slantedWalls(rooms: PlanRoom[]) {
  const walls = new Map<string, { a: Point; b: Point; rooms: number }>()
  for (const r of rooms)
    for (const [a, b] of edges(r.poly)) {
      if (a[0] === b[0] || a[1] === b[1]) continue
      const back = walls.get(`${b}|${a}`)
      if (back) back.rooms++
      else walls.set(`${a}|${b}`, { a, b, rooms: 1 })
    }
  return [...walls.values()]
}

const onWall = (w: Segment, p: Point, q: Point) =>
  p[1 - w.ax] === w.c &&
  q[1 - w.ax] === w.c &&
  Math.min(p[w.ax], q[w.ax]) >= w.a &&
  Math.max(p[w.ax], q[w.ax]) <= w.b

/** How far a wall may go: 40 cm at least are left before the one across the room. */
export function wallRange(w: Wall, together: Wall[] = []): [number, number] {
  let lo = w.c - 3
  let hi = w.c + 3
  for (const r of w.rooms) {
    const mine = edges(r.poly).filter((e) => onWall(w, ...e))
    for (const [p, q] of edges(r.poly)) {
      if (p[1 - w.ax] !== q[1 - w.ax] || p[1 - w.ax] === w.c) continue
      const a = Math.min(p[w.ax], q[w.ax])
      const b = Math.max(p[w.ax], q[w.ax])
      const c = p[1 - w.ax]
      // The other face of the same wall goes with it.
      if (together.some((x) => x !== w && onWall(x, p, q))) continue
      const across = mine.some(
        ([s, t]) =>
          Math.min(b, Math.max(s[w.ax], t[w.ax])) -
            Math.max(a, Math.min(s[w.ax], t[w.ax])) >
          0.01
      )
      if (!across) continue
      if (c < w.c) lo = Math.max(lo, c + 0.4)
      else hi = Math.min(hi, c - 0.4)
    }
  }
  return [Math.min(lo, w.c), Math.max(hi, w.c)]
}

/** The rooms with this wall moved to `c`. */
export function moveWall(rooms: PlanRoom[], w: Wall, c: number): PlanRoom[] {
  const to = (p: Point): Point => (w.ax ? [c, p[1]] : [p[0], c])
  return normalize(
    rooms.map((r) => ({
      ...r,
      poly: r.poly.flatMap((p, i) => {
        const a = r.poly.at(i - 1)!
        const b = r.poly[(i + 1) % r.poly.length]
        const before = onWall(w, a, p)
        const after = onWall(w, p, b)
        if (before && after) return [to(p)]
        if (!before && !after) return [p]
        const other = before ? b : a
        if (other[1 - w.ax] !== w.c) return [to(p)]
        return before ? [to(p), p] : [p, to(p)]
      }),
    }))
  )
}

// Around the rooms of an imported floor, a wall is what is left between two outlines: its two faces
// go together.

/** The two faces of one wall are not further apart. */
export const THICKEST = 0.6

const overlap = (v: Segment, w: Segment) =>
  [Math.max(v.a, w.a), Math.min(v.b, w.b)] as const

/** Half of what is left between the two faces, drawn as one line, of a wall that stops in a room: on the
 * very same line, its outline would close and the wall be lost. */
export const THIN = 0.01
/** Faces this near are those of one line. */
export const ONE_LINE = 2 * THIN + 0.005

/** Both are the faces of a wall: nothing but the wall between them. */
function faceToFace(rooms: PlanRoom[], v: Segment, w: Segment) {
  const [a, b] = overlap(v, w)
  const gap = Math.abs(v.c - w.c)
  if (v.ax !== w.ax || gap < 0.001 || gap > THICKEST || b - a < 0.05)
    return false
  const has = (c: number) => {
    const m = (a + b) / 2
    const p: Point = v.ax ? [c, m] : [m, c]
    return rooms.some((r) => !r.out && inside(r.poly, p))
  }
  const side = Math.sign(w.c - v.c) * 0.05
  return !has((v.c + w.c) / 2) && has(v.c - side) && has(w.c + side)
}

/** This wall with its other faces, and theirs. */
export function wallFaces(rooms: PlanRoom[], walls: Wall[], w: Wall): Wall[] {
  const found = [w]
  for (const v of found)
    found.push(
      ...walls.filter((x) => !found.includes(x) && faceToFace(rooms, v, x))
    )
  return found
}

/** What is built between the two faces of the walls: from `c0` to `c1` across, from `a` to `b` along. */
export type Filling = {
  ax: 0 | 1
  c0: number
  c1: number
  a: number
  b: number
}

export function fillingsOf(
  rooms: PlanRoom[],
  walls: Wall[],
  openings: PlanOpening[]
): Filling[] {
  const corners = rooms.flatMap((r) => (r.out ? [] : r.poly))
  const isWall = (f: Filling, m: number) => {
    const c = (f.c0 + f.c1) / 2
    const p: Point = f.ax ? [c, m] : [m, c]
    return (
      !rooms.some((r) => !r.out && inside(r.poly, p)) &&
      !openings.some(
        (o) =>
          o.kind === "gap" &&
          axisOf(o) === f.ax &&
          o.at >= f.c0 &&
          o.at <= f.c1 &&
          o.from < m &&
          o.from + o.w > m
      )
    )
  }
  const found = walls.flatMap((v) =>
    walls.flatMap((w) => {
      const [a, b] = overlap(v, w)
      if (v.ax !== w.ax || w.c <= v.c || w.c - v.c > THICKEST || b <= a)
        return []
      const bare = [v, w].flatMap((f) =>
        gapsAlong(openings, f).filter((p) => p.gap)
      )
      const stops = [
        ...new Set([
          a,
          b,
          ...corners.map((p) => p[v.ax]),
          ...bare.flatMap((p) => [p.a, p.b]),
        ]),
      ]
        .filter((s) => s >= a && s <= b)
        .sort((s, t) => s - t)
      return stops.slice(1).flatMap((till, i): Filling[] => {
        const from = stops[i]
        const m = (from + till) / 2
        const part = { a: from, b: till }
        return !bare.some((p) => p.a < m && p.b > m) &&
          faceToFace(rooms, { ...v, ...part }, { ...w, ...part })
          ? [{ ax: v.ax, c0: v.c, c1: w.c, ...part }]
          : []
      })
    })
  )
  found.sort((p, q) => p.ax - q.ax || p.c0 - q.c0 || p.c1 - q.c1 || p.a - q.a)
  const whole: Filling[] = []
  for (const f of found) {
    const last = whole.at(-1)
    // Where another wall meets this one, no room is beside it.
    const joint =
      last?.ax === f.ax &&
      last.c0 === f.c0 &&
      last.c1 === f.c1 &&
      f.a - last.b <= THICKEST &&
      (f.a === last.b || isWall(f, (last.b + f.a) / 2))
    if (joint) last.b = f.b
    else whole.push({ ...f })
  }
  return whole
}

/** How far all these faces may go together, from where they are. */
export function facesRange(faces: Wall[]): [number, number] {
  const ranges = faces.map((w) => wallRange(w, faces).map((v) => v - w.c))
  return [
    Math.max(...ranges.map((r) => r[0])),
    Math.min(...ranges.map((r) => r[1])),
  ]
}

/** The rooms, openings and cuts with these faces moved by the same distance. */
export function moveFaces(
  from: { rooms: PlanRoom[]; openings: PlanOpening[]; cuts: Cut[] },
  faces: Wall[],
  by: number
) {
  let { rooms, openings, cuts } = from
  // The one ahead first: the next may take its place.
  for (const w of [...faces].sort((v, x) => (x.c - v.c) * by)) {
    const c = round(w.c + by)
    rooms = moveWall(rooms, w, c)
    openings = stretchGaps(moveOpenings(openings, w, c), w, c)
    // The cuts at its ends became corners; those of the walls it crosses follow it.
    cuts = cuts
      .filter(
        (k) => k.ax !== w.ax || k.c !== w.c || (k.at !== w.a && k.at !== w.b)
      )
      .map((k) =>
        k.ax !== w.ax && k.at === w.c && k.c >= w.a && k.c <= w.b
          ? { ...k, at: c }
          : k
      )
  }
  return { rooms, openings, cuts }
}

/** A room is on both sides of the wall these faces make. */
const inOneRoom = (rooms: PlanRoom[], faces: Wall[]) =>
  faces.some((v, i) =>
    faces.slice(i + 1).some(
      (w) =>
        faceToFace(rooms, v, w) &&
        v.segs.some((s) =>
          w.segs.some((t) => {
            const [a, b] = overlap(s, t)
            return b - a > 0.001 && s.rooms.some((r) => t.rooms.includes(r))
          })
        )
    )
  )

/** These faces on one line, halfway: a wall their rooms share. `null` for a wall that has only one. */
export function joinFaces(
  from: { rooms: PlanRoom[]; openings: PlanOpening[]; cuts: Cut[] },
  faces: Wall[]
) {
  const at = faces.map((w) => w.c)
  const [lo, hi] = [Math.min(...at), Math.max(...at)]
  if (lo === hi) return null
  const axis = faces[0].ax ? "y" : "x"
  const c = round((lo + hi) / 2)
  const thin = inOneRoom(from.rooms, faces) ? THIN : 0
  if (thin && hi - lo < ONE_LINE) return null
  const line = (w: Wall) => round(w.c < (lo + hi) / 2 ? c - thin : c + thin)
  const on = (o: PlanOpening) =>
    o.axis === axis && Math.abs(o.at - c) < thin + 0.001
  let to = from
  for (const w of faces) {
    const kept = new Set(to.openings)
    to = moveFaces(to, [w], round(line(w) - w.c))
    to.openings = to.openings.map((o) =>
      // Measured in the wall it leaves.
      kept.has(o) ? o : { ...o, off: undefined }
    )
  }
  // A door that each face had of its own is one now.
  const openings = to.openings.filter(
    (o, i, all) =>
      !on(o) ||
      !all
        .slice(0, i)
        .some((x) => on(x) && x.from < o.from + o.w && o.from < x.from + x.w)
  )
  return { ...to, openings, c: round(c - thin) }
}

/** The two rooms on both sides of a wall with two faces as one, over the wall too; twice the same for
 * a wall that stops in a room. */
export function withoutFaces(
  rooms: PlanRoom[],
  w: Wall,
  walls: Wall[],
  at: number
): { keep: PlanRoom; gone: PlanRoom; poly: Point[] } | "outer" | "apart" {
  // The end of a wall that stops in a room: the wall itself.
  const sides = walls.filter(
    (x) =>
      x.ax !== w.ax &&
      (x.c === w.a || x.c === w.b) &&
      (x.a === w.c || x.b === w.c)
  )
  const [side] = w.b - w.a <= THICKEST ? sides : []
  if (side && sides.some((x) => faceToFace(rooms, side, x)))
    return withoutFaces(
      rooms,
      side,
      walls.filter((x) => x !== w),
      side.a === w.c ? side.a + 0.02 : side.b - 0.02
    )
  const over = (x: Wall) => x.a <= at && x.b >= at
  const own = (x: Wall) =>
    x.segs.find((s) => s.a <= at && s.b >= at)?.rooms.find((r) => !r.out)
  const other = walls.find((x) => over(x) && faceToFace(rooms, w, x))
  const [r, s] = [own(w), other && own(other)]
  if (!other || !r || !s) return "outer"
  const [a, b] = overlap(w, other)
  const gap: PlanRoom = {
    id: "gap",
    name: "",
    cover: "open",
    poly: w.ax
      ? rectangle(Math.min(w.c, other.c), a, Math.max(w.c, other.c), b)
      : rectangle(a, Math.min(w.c, other.c), b, Math.max(w.c, other.c)),
  }
  if (r.id === s.id) {
    const [around, wall] = normalize([r, gap])
    const poly = unite(around.poly, wall.poly)
    return poly ? { keep: r, gone: r, poly } : "apart"
  }
  const three = normalize([r, s, gap])
  const half = unite(three[0].poly, three[2].poly)
  // Their corners again: the first two made an outline of their own.
  const [first, second] = half
    ? normalize([{ ...r, poly: half }, s])
    : [null, null]
  const poly = first && second && unite(first.poly, second.poly)
  if (!poly) return "apart"
  const [keep, gone] = [r, s].sort((x, y) => area(y.poly) - area(x.poly))
  return { keep, gone, poly }
}

/** Two normalized rooms as one: the edges they share go; none when they do not make one outline. */
export function unite(a: Point[], b: Point[]): Point[] | null {
  const all = [...edges(a), ...edges(b)]
  const key = (p: Point, q: Point) => `${p}|${q}`
  const known = new Set(all.map(([p, q]) => key(p, q)))
  const left = all.filter(([p, q]) => !known.has(key(q, p)))
  if (left.length === all.length || !left.length) return null
  const out = [left[0][0]]
  let e = left[0]
  while (out.length <= left.length) {
    const next = left.find((f) => same(f[0], e[1]))
    if (!next || next === left[0]) break
    out.push(next[0])
    e = next
  }
  return out.length === left.length ? out : null
}

/** The two rooms that become one, under the larger one, when their wall goes at a place of it. */
export function withoutWall(
  rooms: PlanRoom[],
  w: Wall,
  at: number
): { keep: PlanRoom; gone: PlanRoom; poly: Point[] } | "outer" | "apart" {
  const beside = w.segs.find((s) => s.a <= at && s.b >= at)?.rooms ?? []
  const indoor = beside.filter((r) => !r.out)
  const pair = indoor.length ? indoor : beside
  if (pair.length !== 2) return "outer"
  const [keep, gone] = normalize(rooms)
    .filter((r) => pair.some((x) => x.id === r.id))
    .sort((a, b) => area(b.poly) - area(a.poly))
  const poly = keep && gone && unite(keep.poly, gone.poly)
  return poly ? { keep, gone, poly } : "apart"
}

/** The rooms with a wall cut there, so that each of its parts moves alone. */
export function cutWall(rooms: PlanRoom[], w: Wall, at: number): PlanRoom[] {
  const p: Point = w.ax ? [w.c, at] : [at, w.c]
  return rooms.map((r) => ({
    ...r,
    poly: edges(r.poly).flatMap(([a, b]) =>
      onWall(w, a, b) && (a[w.ax] - at) * (b[w.ax] - at) < 0 ? [a, p] : [a]
    ),
  }))
}

/** Normalized rooms with a corner at each cut that still falls within a wall. */
export function cutRooms(rooms: PlanRoom[], cuts: Cut[]): PlanRoom[] {
  let all = normalize(rooms)
  for (const k of cuts) {
    const w = wallsOf(all).find(
      (x) => x.ax === k.ax && x.c === k.c && x.a < k.at && x.b > k.at
    )
    if (w) all = cutWall(all, w, k.at)
  }
  return all
}

/** Where a wall may be cut near a place: at one of its corners when one is near. */
export function cutPlace(w: Pick<Wall, "a" | "b" | "segs">, near: number) {
  const v = round(near, 0.1)
  const at =
    w.segs
      .flatMap((s) => [s.a, s.b])
      .find((x) => Math.abs(x - v) < 0.3 && x > w.a && x < w.b) ?? v
  return at - w.a > 0.299 && w.b - at > 0.299 ? at : null
}

/** The furniture that shows a device, with its floor (none: on the land). */
export const linkedItems = (plan: HomePlan) =>
  [
    { level: undefined, items: plan.site.items },
    ...plan.buildings.flatMap((b) =>
      b.levels.map((l) => ({ level: l.id, items: l.items }))
    ),
  ].flatMap(({ level, items }) =>
    items.flatMap((item) =>
      item.device_id === undefined
        ? []
        : [{ item, level, device_id: item.device_id }]
    )
  )

// ---------- The openings ----------

/** How much of a sliding door is seen: the rest is in its wall. */
export const SLID = 0.45

const axisOf = (o: Pick<PlanOpening, "axis">): 0 | 1 => (o.axis === "x" ? 0 : 1)

export const openingMiddle = (
  o: Pick<PlanOpening, "axis" | "at" | "from" | "w">
): Point =>
  o.axis === "x" ? [o.from + o.w / 2, o.at] : [o.at, o.from + o.w / 2]

/** From which height to which one it goes. */
export const openingHeights = (o: PlanOpening): [number, number] => {
  if (o.kind === "gap") return [0, 100]
  const window = o.kind === "window"
  return [
    window ? (o.sill ?? (o.full ? 0 : 0.9)) : 0,
    o.top ?? (window ? 2.15 : 2.1),
  ]
}

/** The opening is in a wall, all along. */
export function openingHolds(rooms: PlanRoom[], o: PlanOpening) {
  const ax = axisOf(o)
  let end = o.from
  let any = false
  for (const s of wallsOf(rooms)
    .flatMap((w) => w.segs)
    .filter((s) => s.ax === ax && s.c === o.at)
    .sort((a, b) => a.a - b.a))
    if (s.a <= end + 0.001 && s.b > o.from) {
      any = true
      end = Math.max(end, s.b)
    }
  return any && end >= o.from + o.w - 0.001
}

const overlaps = (
  a: Pick<PlanOpening, "axis" | "at" | "from" | "w">,
  b: PlanOpening
) =>
  a.axis === b.axis &&
  a.at === b.at &&
  b.from < a.from + a.w + 0.05 &&
  a.from < b.from + b.w + 0.05

/**
 * The place for an opening of this width nearest to a point: on one wall, over no other. A shorter
 * wall takes a narrower new one (`moved` keeps its width).
 */
export function openingSpot(
  rooms: PlanRoom[],
  openings: PlanOpening[],
  p: Point,
  w: number,
  moved?: PlanOpening,
  far = 0.5
): Pick<PlanOpening, "axis" | "at" | "from" | "w"> | null {
  let best: {
    o: Pick<PlanOpening, "axis" | "at" | "from" | "w">
    d: number
  } | null = null
  for (const s of wallsOf(rooms).flatMap((x) => x.segs)) {
    const width = Math.min(w, round(s.b - s.a - 0.2))
    const from = Math.max(
      s.a + 0.1,
      Math.min(s.b - 0.1 - width, round(p[s.ax] - width / 2, 0.05))
    )
    const d =
      Math.abs(p[1 - s.ax] - s.c) + Math.max(0, s.a - p[s.ax], p[s.ax] - s.b)
    const o = {
      axis: s.ax ? ("y" as const) : ("x" as const),
      at: s.c,
      from: round(from),
      w: width,
    }
    if (d >= far || width < 0.5 || (moved && width < w - 0.001)) continue
    if (openings.some((x) => x.id !== moved?.id && overlaps(o, x))) continue
    if (!best || d < best.d) best = { o, d }
  }
  return best?.o ?? null
}

type Span = Pick<Segment, "ax" | "c" | "a" | "b">

const gapOn = ({ ax, c }: Span, a: number, b: number): PlanOpening => ({
  id: newId("o"),
  kind: "gap",
  axis: ax ? "y" : "x",
  at: c,
  from: round(a),
  w: round(b - a),
})

/** What is left of a gap beside a part of its wall. */
const gapBeside = (o: PlanOpening, w: Span): PlanOpening[] =>
  [
    [o.from, Math.min(o.from + o.w, w.a)],
    [Math.max(o.from, w.b), o.from + o.w],
  ].flatMap(([a, b]) =>
    b - a < 0.1 ? [] : [gapOn({ ...w, ax: axisOf(o), c: o.at }, a, b)]
  )

const meets = (o: PlanOpening, w: Span) =>
  axisOf(o) === w.ax &&
  o.at === w.c &&
  o.from < w.b - 0.001 &&
  o.from + o.w > w.a + 0.001

/** The openings once these parts of walls are not built, or are again. */
export function setGaps(
  openings: PlanOpening[],
  parts: Span[],
  gone: boolean
): PlanOpening[] {
  let all = openings
  for (const w of parts) {
    all = all.flatMap((o) =>
      !meets(o, w)
        ? [o]
        : o.kind === "gap"
          ? gapBeside(o, w)
          : // A door goes with its wall.
            gone
            ? []
            : [o]
    )
    if (gone && w.b - w.a >= 0.1) all = [...all, gapOn(w, w.a, w.b)]
  }
  return all
}

/** The parts of a wall that are built (`false`) or not (`true`), in order. */
export function gapsAlong(
  openings: PlanOpening[],
  w: Span
): { a: number; b: number; gap: boolean }[] {
  const parts: { a: number; b: number; gap: boolean }[] = []
  let at = w.a
  for (const o of openings
    .filter((o) => o.kind === "gap" && meets(o, w))
    .sort((p, q) => p.from - q.from)) {
    const [a, b] = [Math.max(at, o.from), Math.min(w.b, o.from + o.w)]
    if (b - a < 0.001) continue
    if (a - at > 0.001) parts.push({ a: at, b: a, gap: false })
    parts.push({ a, b, gap: true })
    at = b
  }
  if (w.b - at > 0.001) parts.push({ a: at, b: w.b, gap: false })
  return parts
}

/** The openings that still have a wall; a gap keeps the part that has one. */
export function heldOpenings(
  rooms: PlanRoom[],
  openings: PlanOpening[]
): PlanOpening[] {
  const walls = wallsOf(rooms)
  return openings.flatMap((o) => {
    if (openingHolds(rooms, o)) return [o]
    if (o.kind !== "gap") return []
    return walls
      .filter((w) => meets(o, w))
      .map((w) => [Math.max(w.a, o.from), Math.min(w.b, o.from + o.w)] as const)
      .filter(([a, b]) => b - a >= 0.1)
      .map(([a, b]) => gapOn({ ax: axisOf(o), c: o.at, a, b }, a, b))
  })
}

/** The gaps that end on a wall moved to `c` go on ending there. */
export const stretchGaps = (openings: PlanOpening[], w: Span, c: number) =>
  openings.flatMap((o) => {
    if (
      o.kind !== "gap" ||
      axisOf(o) === w.ax ||
      o.at < w.a - 0.001 ||
      o.at > w.b + 0.001
    )
      return [o]
    const ends = [o.from, o.from + o.w]
    const [a, b] = ends.map((v) => (Math.abs(v - w.c) < 0.005 ? c : v))
    if (a === ends[0] && b === ends[1]) return [o]
    return b - a < 0.1 ? [] : [{ ...o, from: round(a), w: round(b - a) }]
  })

/** The openings that follow a wall moved to `c`. */
export const moveOpenings = (openings: PlanOpening[], w: Wall, c: number) =>
  openings
    .flatMap((o) => {
      if (o.kind !== "gap" || !meets(o, w)) return [o]
      if (o.from >= w.a - 0.001 && o.from + o.w <= w.b + 0.001) return [o]
      // Longer than the part that moves.
      const [a, b] = [Math.max(o.from, w.a), Math.min(o.from + o.w, w.b)]
      return [...gapBeside(o, w), ...(b - a < 0.1 ? [] : [gapOn(w, a, b)])]
    })
    .map((o) =>
      axisOf(o) === w.ax &&
      o.at === w.c &&
      o.from + o.w / 2 > w.a &&
      o.from + o.w / 2 < w.b
        ? { ...o, at: c }
        : o
    )

// ---------- What a floor does not cover of the one under it ----------

export type Uncovered = { room: PlanRoom; boxes: Box[]; area: number }

/** The parts of a floor without a floor above, by room, as boxes. */
export function uncovered(
  level: PlanLevel,
  above: PlanLevel | undefined
): Uncovered[] {
  const over = above ? indoor(above) : []
  const cuts = (i: 0 | 1, polys: Point[][]) =>
    [...new Set(polys.flat().map((p) => p[i]))].sort((a, b) => a - b)
  return indoor(level)
    .map((room) => {
      const own = boxOf(room.poly)!
      const polys = [room.poly, ...over.map((r) => r.poly)]
      const xs = cuts(0, polys).filter((v) => v >= own.x0 && v <= own.x1)
      const ys = cuts(1, polys).filter((v) => v >= own.y0 && v <= own.y1)
      const boxes: Box[] = []
      for (let j = 0; j + 1 < ys.length; j++) {
        let run: Box | null = null
        for (let i = 0; i + 1 < xs.length; i++) {
          const c: Point = [(xs[i] + xs[i + 1]) / 2, (ys[j] + ys[j + 1]) / 2]
          if (inside(room.poly, c) && !over.some((r) => inside(r.poly, c))) {
            if (run) run.x1 = xs[i + 1]
            else {
              run = { x0: xs[i], y0: ys[j], x1: xs[i + 1], y1: ys[j + 1] }
              boxes.push(run)
            }
          } else run = null
        }
      }
      // Rows of the same width become one box.
      const merged: Box[] = []
      for (const b of boxes) {
        const up = merged.find(
          (m) => m.y1 === b.y0 && m.x0 === b.x0 && m.x1 === b.x1
        )
        if (up) up.y1 = b.y1
        else merged.push({ ...b })
      }
      return {
        room,
        boxes: merged,
        area: merged.reduce((s, b) => s + (b.x1 - b.x0) * (b.y1 - b.y0), 0),
      }
    })
    .filter((u) => u.area > 0.2)
}

export type Rail = { a: Point; b: Point }

/** The edges of a terrace where one may fall: neither along the house nor inside the terrace. */
export function railsOf(boxes: Box[], house: Point[][]): Rail[] {
  const polys = [
    ...house,
    ...boxes.map((b) => rectangle(b.x0, b.y0, b.x1, b.y1)),
  ]
  const xs = polys.flat().map((p) => p[0])
  const ys = polys.flat().map((p) => p[1])
  const rails: Rail[] = []
  const side = (
    ax: 0 | 1,
    c: number,
    from: number,
    to: number,
    away: number
  ) => {
    const cuts = [...new Set([from, to, ...(ax ? ys : xs)])]
      .filter((v) => v >= from && v <= to)
      .sort((p, q) => p - q)
    let run: [number, number] | null = null
    const point = (v: number, o = 0): Point => (ax ? [c + o, v] : [v, c + o])
    const flush = () => {
      if (run) rails.push({ a: point(run[0]), b: point(run[1]) })
      run = null
    }
    for (let i = 0; i + 1 < cuts.length; i++) {
      const next = point((cuts[i] + cuts[i + 1]) / 2, away * 0.05)
      if (polys.some((poly) => inside(poly, next))) flush()
      else if (run) run[1] = cuts[i + 1]
      else run = [cuts[i], cuts[i + 1]]
    }
    flush()
  }
  for (const b of boxes) {
    side(0, b.y0, b.x0, b.x1, -1)
    side(0, b.y1, b.x0, b.x1, 1)
    side(1, b.x0, b.y0, b.y1, -1)
    side(1, b.x1, b.y0, b.y1, 1)
  }
  return rails
}

/** A piece of wall as it is built: outside or between rooms, with its openings. */
export type WallRun = {
  a: Point
  b: Point
  /** None for a slanted wall, which takes no opening. */
  ax: 0 | 1 | null
  /** Towards the outside; none between two rooms. */
  out: Point | null
  openings: PlanOpening[]
}

/** The walls of normalized rooms, cut where they go from outside to between rooms and where nothing
 * is built. */
export function wallRuns(
  rooms: PlanRoom[],
  openings: PlanOpening[]
): WallRun[] {
  const runs: WallRun[] = []
  const segments = wallsOf(rooms).flatMap((w) => w.segs)
  const outside = (s: Segment): number => {
    if (s.rooms.length > 1) return 0
    const behind = segments.some((x) => {
      const [a, b] = overlap(s, x)
      const gap = Math.abs(x.c - s.c)
      return x.ax === s.ax && gap > 0 && gap < ONE_LINE && b - a > 0.001
    })
    if (behind) return 0
    const m = (s.a + s.b) / 2
    const p: Point = s.ax ? [s.c + 0.01, m] : [m, s.c + 0.01]
    return inside(s.rooms[0].poly, p) ? -1 : 1
  }
  for (const w of wallsOf(rooms)) {
    let last: { side: number; a: number; b: number } | null = null
    const flush = () => {
      if (!last) return
      const { side } = last
      for (const { a, b, gap } of gapsAlong(openings, { ...w, ...last }))
        if (!gap)
          runs.push({
            a: w.ax ? [w.c, a] : [a, w.c],
            b: w.ax ? [w.c, b] : [b, w.c],
            ax: w.ax,
            out: side ? (w.ax ? [side, 0] : [0, side]) : null,
            openings: openings
              .filter((o) => {
                const m = o.from + o.w / 2
                return (
                  o.kind !== "gap" &&
                  axisOf(o) === w.ax &&
                  o.at === w.c &&
                  m > a &&
                  m < b
                )
              })
              .sort((p, q) => p.from - q.from),
          })
    }
    for (const s of w.segs) {
      // The end of a wall drawn as one line.
      if (s.b - s.a < ONE_LINE) continue
      const side = outside(s)
      if (last && last.side === side) last.b = s.b
      else {
        flush()
        last = { side, a: s.a, b: s.b }
      }
    }
    flush()
  }
  for (const { a, b, rooms: n } of slantedWalls(rooms)) {
    const l = Math.hypot(b[0] - a[0], b[1] - a[1])
    // The outlines all turn the same way: outside is always on the same side.
    const out: Point = [(b[1] - a[1]) / l, (a[0] - b[0]) / l]
    runs.push({ a, b, ax: null, out: n > 1 ? null : out, openings: [] })
  }
  return runs
}

/** Against the nearest wall of its room, its back to it; none when no wall is near. */
export function againstWall(
  level: PlanLevel,
  p: Point,
  far = 0.6
): { x: number; y: number; rot: number } | null {
  const rooms = normalize(indoor(level))
  const room = rooms.find((r) => inside(r.poly, p))
  if (!room) return null
  let best: { d: number; at: { x: number; y: number; rot: number } } | null =
    null
  for (const [a, b] of edges(room.poly)) {
    const l = Math.hypot(b[0] - a[0], b[1] - a[1])
    const u: Point = [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
    const k = Math.max(
      0,
      Math.min(l, (p[0] - a[0]) * u[0] + (p[1] - a[1]) * u[1])
    )
    const q: Point = [a[0] + u[0] * k, a[1] + u[1] * k]
    const d = Math.hypot(p[0] - q[0], p[1] - q[1])
    if (d > far || (best && d >= best.d)) continue
    const shared = rooms.some(
      (r) =>
        r !== room && edges(r.poly).some((e) => same(e[0], b) && same(e[1], a))
    )
    // Towards the inside of the room.
    const n: Point = [-u[1], u[0]]
    const off = shared ? 0.08 : 0.13
    best = {
      d,
      at: {
        x: round(q[0] + n[0] * off),
        y: round(q[1] + n[1] * off),
        rot: turn(Math.round((-Math.atan2(n[0], n[1]) * 180) / Math.PI)),
      },
    }
  }
  return best?.at ?? null
}

/** Just inside the nearest room, for what is let go on a wall or beside it; none when all are far. */
export function nearestInside(
  level: PlanLevel,
  [x, y]: Point,
  far = 1
): Point | null {
  let best: { d: number; at: Point } | null = null
  for (const r of level.rooms)
    for (const [a, b] of edges(r.poly)) {
      const l = Math.hypot(b[0] - a[0], b[1] - a[1])
      if (!l) continue
      const u: Point = [(b[0] - a[0]) / l, (b[1] - a[1]) / l]
      const along = (x - a[0]) * u[0] + (y - a[1]) * u[1]
      // Away from the corners, where one step would lead into another wall.
      const edge = Math.min(0.15, l / 2)
      const k = Math.max(edge, Math.min(l - edge, along))
      const q: Point = [a[0] + u[0] * k, a[1] + u[1] * k]
      const d = Math.hypot(x - q[0], y - q[1])
      if (d > far || (best && d >= best.d)) continue
      const at = [0.15, -0.15]
        .map((s): Point => [round(q[0] - u[1] * s), round(q[1] + u[0] * s)])
        .find((p) => inside(r.poly, p))
      if (at) best = { d, at }
    }
  return best?.at ?? null
}

/** The opening nearest to a point, for what goes on one. */
export function nearestOpening(level: PlanLevel, p: Point, far = 1.5) {
  let best: { o: PlanOpening; d: number } | null = null
  for (const o of level.openings) {
    if (o.kind === "gap") continue
    const m = openingMiddle(o)
    const d = Math.hypot(m[0] - p[0], m[1] - p[1])
    if (d < far && (!best || d < best.d)) best = { o, d }
  }
  return best?.o ?? null
}

/** A place in a room away from what is already there: its middle first, then around it. */
export function freeSpot(poly: Point[], taken: Point[], apart = 0.9): Point {
  const c = middle(poly)
  const free = (p: Point) =>
    inside(poly, p) &&
    taken.every((q) => Math.hypot(p[0] - q[0], p[1] - q[1]) > apart * 0.9)
  if (free(c)) return c
  for (let ring = 1; ring < 12; ring++) {
    const n = ring * 6
    for (let i = 0; i < n; i++) {
      const a = (i / n) * 2 * Math.PI
      const p: Point = [
        round(c[0] + Math.cos(a) * ring * apart),
        round(c[1] + Math.sin(a) * ring * apart),
      ]
      if (free(p)) return p
    }
  }
  return c
}
