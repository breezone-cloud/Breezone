import {
  levelOf,
  newLevel,
  round,
  turn,
  withBuilding,
  withLevel,
  type HomePlan,
  type PlanBuilding,
  type PlanImage,
  type Point,
} from "./home-plan"

// Lays the image of a plan on a floor. An image is in pixels, a floor in metres.

/** How an image lies on a floor. */
export type Laid = {
  /** A point of the image, and where it is on the floor. */
  of: Point
  at: Point
  /** Metres for a pixel. */
  k: number
  rot: number
  /** Mirrored, left to right, before it is turned. */
  flip: boolean
}

/** A part of an image. */
export type Cut = { x: number; y: number; w: number; h: number }

export const middleOf = (c: Cut): Point => [c.x + c.w / 2, c.y + c.h / 2]
const corners = ({ x, y, w, h }: Cut): Point[] => [
  [x, y],
  [x + w, y],
  [x + w, y + h],
  [x, y + h],
]

const distance = (a: Point, b: Point) => Math.hypot(b[0] - a[0], b[1] - a[1])
const angle = (a: Point, b: Point) =>
  (Math.atan2(b[1] - a[1], b[0] - a[0]) * 180) / Math.PI
const turned = ([x, y]: Point, deg: number): Point => {
  const r = (deg * Math.PI) / 180
  return [x * Math.cos(r) - y * Math.sin(r), x * Math.sin(r) + y * Math.cos(r)]
}

/** Where a point of the image is on the floor. */
export function onFloor(l: Laid, [u, v]: Point): Point {
  const [x, y] = turned(
    [(u - l.of[0]) * l.k * (l.flip ? -1 : 1), (v - l.of[1]) * l.k],
    l.rot
  )
  return [l.at[0] + x, l.at[1] + y]
}

/** The point of the image that is there on the floor. */
export function onImage(l: Laid, [x, y]: Point): Point {
  const [u, v] = turned([x - l.at[0], y - l.at[1]], -l.rot)
  return [l.of[0] + (u / l.k) * (l.flip ? -1 : 1), l.of[1] + v / l.k]
}

/** The same place, changed around a point of the image, which stays where it is. */
export const around = (
  l: Laid,
  p: Point,
  change: Partial<Pick<Laid, "k" | "rot" | "flip">>
): Laid => {
  const next = { ...l, of: p, at: onFloor(l, p), ...change }
  return { ...next, rot: turn(next.rot) }
}

/** Moved and turned for two points of the image to be over two of the floor; its scale stays. */
export function alignTwo(
  l: Laid,
  a: Point,
  toA: Point,
  b: Point,
  toB: Point
): Laid {
  const straight = { ...l, rot: 0 }
  const now = angle(onFloor(straight, a), onFloor(straight, b))
  return { ...l, of: a, at: toA, rot: turn(angle(toA, toB) - now) }
}

/** How much longer the second pair is than the first on the floor: 1 when the scale is right. */
export const stretch = (l: Laid, a: Point, toA: Point, b: Point, toB: Point) =>
  distance(toA, toB) / (distance(a, b) * l.k)

/** What is kept of an image, from how the whole of it lies. */
export function imageFrom(id: string, l: Laid, cut: Cut): PlanImage {
  const [x, y] = onFloor(l, middleOf(cut))
  return {
    id,
    x: round(x, 0.001),
    y: round(y, 0.001),
    w: round(cut.w * l.k, 0.001),
    d: round(cut.h * l.k, 0.001),
    rot: round(l.rot, 0.01),
    ...(l.flip ? { flip: true } : {}),
  }
}

/** How an image already placed lies, from its size in pixels. */
export const laidFrom = (i: PlanImage, w: number, h: number): Laid => ({
  of: [w / 2, h / 2],
  at: [i.x, i.y],
  k: i.w / w,
  rot: i.rot,
  flip: !!i.flip,
})

/** The corners of an image on its floor. */
export const imageCorners = (i: PlanImage): Point[] =>
  corners({ x: 0, y: 0, w: i.w, h: i.d }).map((p) =>
    onFloor(laidFrom(i, i.w, i.d), p)
  )

/** For SVG: from the frame of an image, its middle at the origin, to the one of the floor. */
export const imageTransform = (i: PlanImage) =>
  `translate(${i.x} ${i.y}) rotate(${i.rot})${i.flip ? " scale(-1 1)" : ""}`

/** For SVG: from the pixels of an image to the floor. */
export const laidTransform = (l: Laid) =>
  `translate(${l.at.join(" ")}) rotate(${l.rot}) scale(${l.flip ? -l.k : l.k} ${l.k}) translate(${-l.of[0]} ${-l.of[1]})`

/** The line the scale is read on: straight along the image, when it nearly is. */
export function straightLine(fixed: Point, p: Point): Point {
  const near = distance(fixed, p) * 0.015
  return [
    Math.abs(p[0] - fixed[0]) < near ? fixed[0] : p[0],
    Math.abs(p[1] - fixed[1]) < near ? fixed[1] : p[1],
  ]
}

/** Which floor an image is for: one there already, or one to add at this rank. */
export type ImagePlace =
  { level: string } | { building: string; at: number; name: string }

/** The floors around the one of an image: the closest to the ground first. */
export function nextTo(building: PlanBuilding, place: ImagePlace) {
  const { levels, ground } = building
  const own =
    "level" in place ? levels.findIndex((l) => l.id === place.level) : -1
  const [below, above] =
    "level" in place
      ? [levels[own - 1], levels[own + 1]]
      : [levels[place.at - 1], levels[place.at]]
  const up = "level" in place ? own > ground : place.at > ground
  return (up ? (below ?? above) : (above ?? below)) ?? null
}

/** The plan with a floor slipped in at this rank. */
export const withFloorAt = (
  plan: HomePlan,
  building: string,
  at: number,
  floor: HomePlan["buildings"][number]["levels"][number]
) =>
  withBuilding(plan, building, (b) => ({
    ...b,
    // One slipped under the ground floor pushes it up in the list.
    ground: at <= b.ground ? b.ground + 1 : b.ground,
    levels: [...b.levels.slice(0, at), floor, ...b.levels.slice(at)],
  }))

/**
 * The plan with this image on its floor, and the id of the floor. `blank`: nothing was drawn, the
 * room a new plan comes with goes.
 */
export function withImage(
  plan: HomePlan,
  place: ImagePlace,
  image: PlanImage,
  blank = false
): { plan: HomePlan; level: string } {
  if ("level" in place)
    return {
      level: place.level,
      plan: levelOf(plan, place.level)
        ? withLevel(plan, place.level, (l) => ({
            ...l,
            ...(blank ? { rooms: [], openings: [], items: [] } : {}),
            image,
          }))
        : plan,
    }
  const floor = { ...newLevel(place.name), image }
  return {
    level: floor.id,
    plan: withFloorAt(plan, place.building, place.at, floor),
  }
}
