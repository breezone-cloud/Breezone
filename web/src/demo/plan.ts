// The 3D plan of the demonstration's home: two floors, a garage, a garden (metres).
import {
  rectangle,
  type HomePlan,
  type PlacedDevice,
  type PlanItem,
  type PlanOpening,
  type PlanRoom,
} from "@/lib/home-plan"
import { ID } from "@/demo/energy"
import { roomName } from "@/demo/home"
import { w } from "@/demo/words"

let next = 1
const id = (kind: string) => `${kind}${next++}`

const room = (
  room_id: number | null,
  box: [number, number, number, number],
  more: Partial<PlanRoom> = {}
): PlanRoom => ({
  id: id("r"),
  name: room_id ? roomName(room_id) : "",
  ...(room_id ? { room_id } : {}),
  poly: rectangle(...box),
  floor: "wood",
  cover: "roof",
  ...more,
})
const opening = (
  kind: PlanOpening["kind"],
  axis: "x" | "y",
  at: number,
  from: number,
  width: number,
  more: Partial<PlanOpening> = {}
): PlanOpening => ({ id: id("o"), kind, axis, at, from, w: width, ...more })
const item = (
  kind: string,
  x: number,
  y: number,
  rot = 0,
  more: Partial<PlanItem> = {}
): PlanItem => ({ id: id("i"), kind, x, y, rot, ...more })
const placed = (
  device_id: number,
  level: string | undefined,
  x: number,
  y: number,
  h: number,
  rot = 0,
  look?: string
): PlacedDevice => ({
  device_id,
  ...(level ? { level } : {}),
  x,
  y,
  h,
  rot,
  ...(look ? { look } : {}),
})

const DOWN = "ground"
const UP = "upstairs"
const X = 6
const Y = 7

export const plan: HomePlan = {
  version: 1,
  site: {
    w: 26,
    d: 22,
    north: 20,
    items: [
      item("tree", 2.5, 3),
      item("tree", 23.5, 5),
      item("fir", 3, 17),
      item("bush", 4.5, 11),
      item("flowers", 5, 14),
      item("hedge", 13, 0.6),
      item("lounger", 15, 4.5, 180),
      item("parasol", 16.2, 4.5),
      item("barbecue", 5.2, 5.5, 90),
      item("car", 18.2, 18.2, 0, { device_id: ID.charger }),
      item("solar_panels", 21.5, 12, 180, { device_id: ID.inverter }),
    ],
  },
  buildings: [
    {
      id: "house",
      name: w("Maison", "Home", "Casa"),
      x: X,
      y: Y,
      rot: 0,
      roof: "gable",
      ground: 0,
      levels: [
        {
          id: DOWN,
          name: w("Rez-de-chaussée", "Ground floor", "Planta baja"),
          h: 2.5,
          slab: 0.2,
          rooms: [
            room(1, [0, 0, 6, 5]),
            room(4, [6, 0, 10, 5], { floor: "tile" }),
            room(2, [0, 5, 3.6, 8]),
            room(9, [3.6, 5, 7, 8], { floor: "tile" }),
            room(null, [7, 5, 10, 8], {
              name: w("Buanderie", "Laundry", "Lavadero"),
              floor: "tile",
            }),
            room(6, [10, 2.5, 14, 8], { floor: "concrete" }),
            room(null, [0, -3, 6, 0], {
              name: w("Terrasse", "Terrace", "Terraza"),
              out: true,
              floor: "deck",
              cover: "open",
            }),
          ],
          openings: [
            opening("window", "x", 0, 1.6, 2.8, { full: true }),
            opening("window", "x", 0, 7.2, 1.4),
            opening("gap", "y", 6, 0.8, 3.4),
            opening("window", "y", 0, 5.9, 1.2),
            opening("door", "x", 5, 4.6, 0.9),
            opening("door", "y", 3.6, 6.4, 0.8),
            opening("door", "y", 7, 6, 0.8),
            opening("door", "y", 10, 6, 0.8),
            opening("door", "x", 8, 4.9, 0.95),
            opening("gate", "x", 8, 10.7, 2.6),
          ],
          items: [
            item("sofa", 2.6, 3.9, 180),
            item("coffee_table", 2.6, 2.7),
            item("rug", 2.6, 2.7),
            item("tv_unit", 0.4, 2.6, 270),
            item("armchair", 4.6, 2.7, 90),
            item("plant", 5.5, 0.5),
            item("dining", 7.4, 3.4),
            item("counter", 8.2, 0.4),
            item("sink", 7, 0.4),
            item("cooker", 9.6, 0.4),
            item("fridge", 9.6, 2, 90, { device_id: ID.fridge }),
            item("desk", 1.8, 5.5),
            item("shelf", 0.3, 7.2, 270),
            item("stairs", 6.4, 6.4),
            item("washer", 9.5, 7.5, 180, { device_id: ID.washer }),
            item("water_heater", 9.5, 5.5, 0, { device_id: ID.waterHeater }),
            item("battery", 13.6, 3.6, 90, { device_id: ID.battery }),
            item("meter", 13.8, 4.8, 90, { device_id: ID.grid }),
          ],
        },
        {
          id: UP,
          name: w("Étage", "Upstairs", "Planta alta"),
          h: 2.5,
          slab: 0.2,
          rooms: [
            room(3, [0, 0, 5, 4.5]),
            room(7, [5, 0, 10, 4.5]),
            room(8, [0, 4.5, 3.6, 8]),
            room(null, [3.6, 4.5, 7, 8], {
              name: w("Palier", "Landing", "Rellano"),
            }),
            room(5, [7, 4.5, 10, 8], { floor: "tile" }),
          ],
          openings: [
            opening("window", "x", 0, 1.8, 1.4),
            opening("window", "x", 0, 6.8, 1.4),
            opening("window", "x", 8, 8, 0.8),
            opening("window", "x", 8, 4.8, 1),
            opening("door", "x", 4.5, 3.9, 0.8),
            opening("door", "x", 4.5, 5.6, 0.8),
            opening("door", "y", 3.6, 6.2, 0.8),
            opening("door", "y", 7, 6.2, 0.8),
          ],
          items: [
            item("bed", 2.4, 3.2, 180),
            item("nightstand", 0.9, 4.1, 180),
            item("dresser", 4.6, 1.6, 90),
            item("bed_single", 9.2, 1.5),
            item("desk", 6.6, 4, 180),
            item("wardrobe", 1.8, 4.9),
            item("wardrobe", 1.8, 7.6, 180),
            item("bath", 9.4, 6.6, 90),
            item("basin", 8.2, 4.8),
            item("toilet", 7.5, 7.5, 180),
          ],
        },
      ],
    },
  ],
  devices: [
    placed(141, DOWN, 4.6, 0.15, 2.15, 0, "ac"),
    placed(142, DOWN, 0.15, 7.4, 2.15, 270, "ac"),
    placed(143, UP, 4, 0.15, 2.15, 0, "ac"),
    placed(144, UP, 9.2, 0.15, 2.15, 0, "ac"),
    placed(145, UP, 0.15, 6.2, 2.15, 270, "ac"),
    placed(101, DOWN, 5.4, 4.4, 0, 0, "floor_lamp"),
    placed(105, DOWN, 0.15, 2.6, 0.5, 270, "strip"),
    placed(102, DOWN, 7.4, 3.4, 1.75, 0, "pendant"),
    placed(103, UP, 0.9, 4.1, 0.5, 0, "table_lamp"),
    placed(104, DOWN, 1.2, 5.5, 0.75, 0, "table_lamp"),
    placed(106, undefined, 9.5, 17.5, 0, 0, "garden_lamp"),
    placed(111, DOWN, 3, 0, 0, 0, "shutter"),
    placed(112, DOWN, 7.9, 0, 0, 0, "shutter"),
    placed(113, UP, 2.5, 0, 0, 0, "shutter"),
    placed(114, DOWN, 0, 6.5, 0, 270, "shutter"),
    placed(115, DOWN, 12, 8, 0, 0, "shutter"),
    placed(ID.charger, DOWN, 13.7, 8.1, 1.1, 0, "charger"),
    placed(161, DOWN, 0.15, 2.6, 1.05, 270, "tv"),
    placed(162, DOWN, 0.4, 0.7, 0.5, 270, "speaker"),
    placed(163, DOWN, 8.8, 0.3, 0.95, 0, "speaker"),
    placed(164, DOWN, 5.6, 1.6, 0, 270, "robot"),
    placed(166, DOWN, 4.6, 8.1, 1.3, 0, "camera"),
    placed(167, DOWN, 9.8, -0.1, 2.3, 180, "camera"),
    placed(176, DOWN, 7, 0.7, 0, 0, "leak"),
    placed(177, DOWN, 5.2, 6.4, 2.46, 0, "smoke"),
    placed(ID.bathHeater, UP, 7.1, 5.4, 0.3, 270, "towel_rail"),
    placed(ID.bedroomHeater, UP, 7.5, 0.12, 0.12, 0, "radiator"),
    placed(132, UP, 8.5, 6, 2.46, 0, "vent"),
  ],
}
