import type { DeviceView, Installation, Room } from "@/lib/api"
import { traitName } from "@/lib/device-icons"
import { isInternet } from "@/lib/internet"
import { goesWith } from "@/lib/selected-installation"

/** « RdcCuisine », « RDC-cuisine » → rdc, cuisine: Airzone names have no spaces. */
export function words(name: string): string[] {
  return name
    .replace(/(\p{Ll})(\p{Lu})/gu, "$1 $2")
    .replace(/(\p{Lu})(\p{Lu}\p{Ll})/gu, "$1 $2")
    .replace(/(\p{L})(\p{N})/gu, "$1 $2")
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .split(/[^\p{L}\p{N}]+/u)
    .filter(Boolean)
}

/** Shorter, the end of a name cut by its maker says too little. */
const CUT = 5

/** Where the words of a room are in those of a device: the last one may be cut (« Reunio »). */
function find(room: string[], device: string[]): number {
  return device.findIndex((_, at) =>
    room.every((w, i) => {
      const said = device[at + i]
      if (said === w) return true
      return (
        said !== undefined &&
        at + i === device.length - 1 &&
        i === room.length - 1 &&
        said.length >= CUT &&
        w.startsWith(said)
      )
    })
  )
}

/** The room the name of a device tells; none when several could be meant. */
export function guessRoom(name: string, rooms: Room[]): Room | null {
  const device = words(name)
  const all = rooms
    .map((room) => ({ room, words: words(room.name) }))
    .filter((r) => r.words.length > 0)
  const found = all
    .map((r) => ({ ...r, at: find(r.words, device) }))
    .filter((r) => r.at >= 0)
    .sort((a, b) => b.words.length - a.words.length)
  const best = found[0]
  if (!best || found[1]?.words.length === best.words.length) return null
  // « Chambre 3 » is not « Chambre » where the rooms are numbered.
  const next = device[best.at + best.words.length]
  const numbered = all.some(
    (r) =>
      r.words.length > best.words.length &&
      best.words.every((w, i) => r.words[i] === w) &&
      /^\d+$/.test(r.words[best.words.length])
  )
  return numbered && next && /^\d+$/.test(next) ? null : best.room
}

/** What runs the home without being in a room: gateways, figures of a machine, calendars… */
const ROOMLESS = new Set([
  "gateway",
  "network.mesh",
  "zigbee.bridge",
  "radio.adapter",
  "generic.sensor",
  "calendar.agenda",
  "calendar.day",
  "solar.forecast",
  "media.catalog",
  "audio.deck",
  "audio.mixer",
  "light.show",
])

/** Whether a device is somewhere in the house, so that its room is worth asking. */
export const inTheHouse = (d: Pick<DeviceView, "kind" | "traits" | "source">) =>
  !isInternet(d) &&
  [d.kind, ...d.traits.map(traitName)].some(
    // « sensor » says nothing of what is measured: its traits do.
    (n) => n !== "sensor" && !ROOMLESS.has(n)
  )

/**
 * The devices of the installation chosen, by what is left to do. One through another Breezone
 * server has its rooms there: its zones are left out.
 */
export function sortByRoom(
  devices: DeviceView[],
  inst: Installation | null,
  all: Installation[]
) {
  const mine = devices.filter(
    (d) =>
      goesWith(d, inst, all) &&
      (d.installation_id === null || inst?.access === "local")
  )
  const unplaced = mine.filter((d) => !d.room_id)
  return {
    placed: mine.filter((d) => d.room_id),
    toPlace: unplaced.filter(inTheHouse),
    others: unplaced.filter((d) => !inTheHouse(d)),
  }
}
