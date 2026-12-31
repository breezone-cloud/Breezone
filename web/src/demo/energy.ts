// The energy of the demonstration's home: powers that follow the time of day, so that the figures
// of now, the curves and the totals agree. The app's demonstration uses the same (DemoModules.kt).
import type {
  DayEnergy,
  EnergyDay,
  EnergyLines,
  EnergyLive,
  EnergyPeriod,
  PricePeriod,
  PriceView,
  TariffView,
} from "@/lib/api"
import { w } from "@/demo/words"

export const STEP = 900
const DAY = 86_400
/** The history goes back that far (days). */
export const DAYS = 400
const CAPACITY = 10_000
const BATTERY_MAX = 2_500
const NIGHT_CHARGE = 7_360

export const ID = {
  grid: 121,
  waterHeater: 123,
  charger: 124,
  inverter: 125,
  battery: 126,
  washer: 171,
  tvPlug: 172,
  fridge: 173,
  bathHeater: 181,
  bedroomHeater: 182,
} as const

export const now = () => Math.floor(Date.now() / 1000)

export function midnight(ts = now(), days = 0) {
  const d = new Date(ts * 1000)
  return (
    new Date(d.getFullYear(), d.getMonth(), d.getDate() + days).getTime() / 1000
  )
}

export function dayName(ts: number) {
  const d = new Date(ts * 1000)
  const two = (n: number) => String(n).padStart(2, "0")
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`
}

/** Midnight of a day written `2026-05-31`. */
export function dayStart(name: string) {
  const [y, m, d] = name.split("-").map(Number)
  return new Date(y, m - 1, d).getTime() / 1000
}

export function hourOf(ts: number) {
  const d = new Date(ts * 1000)
  return d.getHours() + d.getMinutes() / 60
}

const dayNumber = (ts: number) => Math.round(midnight(ts) / DAY)
const within = (h: number, from: number, to: number) => h >= from && h < to
export const r1 = (v: number) => Math.round(v * 10) / 10

/** The sun on the roof (W): a bell from 7:30 to 18:30, a few clouds, some days greyer. */
export function solar(ts: number) {
  const h = hourOf(ts)
  if (h < 7.5 || h > 18.5) return 0
  const bell = Math.sin(((h - 7.5) / 11) * Math.PI)
  const clouds = 1 - 0.18 * Math.max(0, Math.sin(ts / 1700))
  const past = midnight(ts) < midnight()
  const grey = past ? 0.6 + 0.4 * Math.abs(Math.sin(dayNumber(ts) * 1.7)) : 1
  return Math.round(4200 * bell * bell * clouds * grey)
}

/** What each measured device draws by itself (W). */
const DRAWS: Record<number, (ts: number) => number> = {
  [ID.waterHeater]: (ts) => (within(hourOf(ts), 11.5, 14.5) ? 1800 : 0),
  [ID.washer]: (ts) =>
    dayNumber(ts) % 2 === 0 && within(hourOf(ts), 10, 11.25)
      ? 420 + 380 * Math.max(0, Math.sin(ts / 500))
      : 0,
  [ID.tvPlug]: (ts) => (within(hourOf(ts), 19, 23) ? 95 : 4),
  [ID.fridge]: (ts) => (Math.sin(ts / 600) > 0.2 ? 85 : 3),
  [ID.bathHeater]: (ts) =>
    within(hourOf(ts), 6.5, 8) || within(hourOf(ts), 19, 20) ? 600 : 0,
  [ID.bedroomHeater]: (ts) =>
    within(hourOf(ts), 6, 7.5) || within(hourOf(ts), 20, 22)
      ? 750
      : within(hourOf(ts), 0, 6)
        ? 180
        : 0,
}

/** What the visitor changed: the power a device draws since, until the page is reloaded. */
const chosen = new Map<number, { since: number; power: number }>()

export const choosePower = (id: number, power: number) =>
  chosen.set(id, { since: now(), power })

/** The home without its measured devices (W): what is always on, the meals. */
function rest(ts: number) {
  const h = hourOf(ts)
  let v = 260 + 60 * Math.sin(ts / 900)
  if (within(h, 6.5, 8.5)) v += 600
  if (within(h, 12, 13.5)) v += 550
  if (within(h, 18.5, 21.5)) v += 1100
  return v
}

function draw(id: number, ts: number): number {
  const c = chosen.get(id)
  // From the quarter of an hour the visitor changed it in, so that the flows of now follow.
  if (c && ts + STEP > c.since) return c.power
  return id === ID.charger ? car(ts) : (DRAWS[id]?.(ts) ?? 0)
}

const measured = Object.keys(DRAWS).map(Number)
const base = (ts: number) =>
  rest(ts) + measured.reduce((sum, id) => sum + draw(id, ts), 0)

/** One night out of two, at the off-peak price. */
export const chargesAtNight = (ts: number) =>
  within(hourOf(ts), 22, 24) && dayNumber(ts) % 2 === 0

/** The car charges on what the sun leaves, from 6 A, and at night. */
function car(ts: number) {
  if (chargesAtNight(ts)) return NIGHT_CHARGE
  if (!within(hourOf(ts), 10.5, 16.5)) return 0
  const amps = Math.min(16, Math.floor((solar(ts) - base(ts) - 250) / 230))
  return amps >= 6 ? amps * 230 : 0
}

export const power = (id: number, ts = now()) => Math.round(draw(id, ts))

const consumerIds = [ID.charger, ...measured]

type Point = {
  ts: number
  grid: number
  solar: number
  battery: number
  home: number
  soc: number
  by: number[]
}

const days = new Map<number, Point[]>()

/** The day by quarters of an hour, the battery filled by the sun then emptied by the evening. */
function curve(start: number): Point[] {
  const kept = days.get(start)
  if (kept) return kept
  const over = start < midnight()
  const until = over ? midnight(start, 1) : now() + 1
  const points: Point[] = []
  let stored = 0.24 * CAPACITY
  for (let ts = start; ts < until; ts += STEP) {
    const by = consumerIds.map((id) => draw(id, ts))
    const sun = solar(ts)
    const home = Math.round(rest(ts) + by.reduce((a, b) => a + b, 0))
    const wanted = Math.max(-BATTERY_MAX, Math.min(BATTERY_MAX, sun - home))
    const room = wanted > 0 ? CAPACITY - stored : stored - CAPACITY / 10
    const most = (Math.max(0, room) * 3600) / STEP
    const battery = Math.round(
      wanted > 0 ? Math.min(wanted, most) : Math.max(wanted, -most)
    )
    stored += (battery * STEP) / 3600
    points.push({
      ts,
      solar: sun,
      home,
      battery,
      grid: home + battery - sun,
      soc: Math.round((stored / CAPACITY) * 100),
      by,
    })
  }
  if (over) days.set(start, points)
  return points
}

const today = () => curve(midnight())
export const flowsNow = () => today().at(-1)!

/** A point of the curve, for the history of the meters. */
export function flowsAt(ts: number): Point {
  const points = curve(midnight(ts))
  const i = Math.floor((ts - points[0].ts) / STEP)
  return points[Math.max(0, Math.min(points.length - 1, i))]
}

const kwh = (watts: number[]) =>
  Math.round((watts.reduce((a, b) => a + b, 0) * STEP) / 3600) / 1000
const above = (v: number) => Math.max(0, v)

export const energyToday = (id: number) =>
  id === ID.inverter
    ? kwh(today().map((p) => p.solar))
    : kwh(today().map((p) => p.by[consumerIds.indexOf(id)] ?? 0))

// ---------- The price: peak and off-peak hours ----------

const PEAK = { price: 0.2065, name: w("Heures pleines", "Peak", "Punta") }
const OFF = { price: 0.1579, name: w("Heures creuses", "Off-peak", "Valle") }
const EXPORT = 0.04
const SUBSCRIPTION = 15.47
const PROFILE = w("Tous les jours", "Every day", "Todos los días")
const slotAt = (ts: number) => (within(hourOf(ts), 6, 22) ? PEAK : OFF)

export function tariff(): TariffView {
  return {
    can_edit: true,
    contract: {
      country: "FR",
      supplier: null,
      offer: "custom",
      power_kva: 9,
      currency: "EUR",
      offpeak: [{ from: "22:00", to: "06:00" }],
    },
    versions: [
      {
        valid_from: dayName(midnight(now(), -DAYS)),
        tariff: {
          subscription: SUBSCRIPTION,
          export_price: EXPORT,
          profiles: [
            {
              id: "normal",
              name: PROFILE,
              color: null,
              slots: [
                { start: "00:00", ...OFF },
                { start: "06:00", ...PEAK },
                { start: "22:00", ...OFF },
              ],
            },
          ],
          calendar: {
            day_start: "00:00",
            weekdays: Array(7).fill("normal"),
            colors: {},
          },
        },
      },
    ],
  }
}

export function price(hours: number): PriceView {
  const t = now()
  const slot = (ts: number) => ({
    price: slotAt(ts).price,
    slot: slotAt(ts).name,
    profile: "normal",
    profile_name: PROFILE,
    color: null,
  })
  const periods: PricePeriod[] = []
  let start = t
  const end = t + hours * 3600
  while (start < end) {
    const m = midnight(start)
    const next = [6, 22, 30].map((h) => m + h * 3600).find((x) => x > start)!
    const stop = Math.min(end, next)
    periods.push({ start, end: stop, ...slot(start) })
    start = stop
  }
  return {
    currency: "EUR",
    now: { ...slot(t), day: dayName(t) },
    periods,
    tempo: null,
  }
}

function cost(points: Point[]): DayEnergy["cost"] {
  const euros = (f: (p: Point) => number) =>
    Math.round(points.reduce((sum, p) => sum + f(p), 0) * 100) / 100
  const part = STEP / 3600 / 1000
  return {
    energy: euros((p) => above(p.grid) * part * slotAt(p.ts).price),
    subscription: Math.round((SUBSCRIPTION / 30.4) * 100) / 100,
    saved: euros((p) => (p.solar - above(-p.grid)) * part * slotAt(p.ts).price),
    earned: euros((p) => above(-p.grid) * part * EXPORT),
  }
}

// ---------- What the pages read ----------

export type Named = (id: number) => { name: string; room_id: number | null }

const consumer = (id: number, of: Named) => ({
  name: of(id).name,
  device_id: id,
  room_id: of(id).room_id,
})

export function live(of: Named): EnergyLive {
  const p = flowsNow()
  const consumers = consumerIds
    .map((id, i) => ({ ...consumer(id, of), power: Math.round(p.by[i]) }))
    .sort((a, b) => b.power - a.power)
  return {
    roles: { grid: true, solar: true, battery: true, consumption: true },
    grid: p.grid,
    solar: p.solar,
    battery: p.battery,
    home: p.home,
    consumers,
    other: p.home - consumers.reduce((sum, c) => sum + c.power, 0),
  }
}

function totals(start: number, of: Named): DayEnergy {
  const points = curve(start)
  const exported = kwh(points.map((p) => above(-p.grid)))
  const production = kwh(points.map((p) => p.solar))
  const consumption = kwh(points.map((p) => p.home))
  const imported = kwh(points.map((p) => above(p.grid)))
  const consumers = consumerIds
    .map((id, i) => ({
      ...consumer(id, of),
      energy: kwh(points.map((p) => p.by[i])),
    }))
    .sort((a, b) => b.energy - a.energy)
  return {
    day: dayName(start),
    imported,
    exported,
    production,
    charged: kwh(points.map((p) => above(p.battery))),
    discharged: kwh(points.map((p) => above(-p.battery))),
    consumption,
    self_consumed: Math.max(0, r1(production - exported)),
    consumers,
    other: Math.max(
      0,
      r1(consumption - consumers.reduce((sum, c) => sum + c.energy, 0))
    ),
    devices: [
      { device_id: ID.grid, energy_in: imported, energy_out: exported },
      { device_id: ID.inverter, energy_in: 0, energy_out: production },
      ...consumers.map((c) => ({
        device_id: c.device_id,
        energy_in: c.energy,
        energy_out: 0,
      })),
    ],
    cost: cost(points),
  }
}

const lines = (points: (Point | null)[], of: Named): EnergyLines => ({
  consumers: consumerIds.map((id, i) => ({
    ...consumer(id, of),
    power: points.map((p) => (p ? Math.round(p.by[i]) : null)),
  })),
  other: points.map((p) =>
    p ? Math.round(p.home - p.by.reduce((a, b) => a + b, 0)) : null
  ),
})

const flows = ({ ts, grid, solar, battery, home }: Point) => ({
  ts,
  grid,
  solar,
  battery,
  home,
})

export function day(date: string | null, of: Named): EnergyDay {
  const start = midnight(date ? dayStart(date) : now())
  const points = curve(Math.min(start, midnight()))
  return {
    date: dayName(start),
    bucket: STEP,
    points: points.map(flows),
    totals: totals(start, of),
    lines: lines(points, of),
  }
}

export const lastDays = (n: number, of: Named) =>
  Array.from({ length: Math.min(DAYS, Math.max(1, n)) }, (_, i) => i)
    .reverse()
    .map((back) => totals(midnight(now(), -back), of))

export function period(
  n: number,
  end: string | null,
  bucket: number | null,
  of: Named
): EnergyPeriod {
  const last = Math.min(end ? dayStart(end) : midnight(), midnight())
  const step = Math.max(STEP, bucket ?? (n <= 7 ? 7200 : DAY))
  const all = Array.from({ length: n }, (_, i) =>
    curve(midnight(last, i - n + 1))
  ).flat()
  const size = Math.round(step / STEP)
  const points: Point[] = []
  for (let i = 0; i < all.length; i += size) {
    const part = all.slice(i, i + size)
    const mean = (f: (p: Point) => number) =>
      Math.round(part.reduce((sum, p) => sum + f(p), 0) / part.length)
    points.push({
      ts: part[0].ts,
      grid: mean((p) => p.grid),
      solar: mean((p) => p.solar),
      battery: mean((p) => p.battery),
      home: mean((p) => p.home),
      soc: mean((p) => p.soc),
      by: consumerIds.map((_, k) => mean((p) => p.by[k])),
    })
  }
  return {
    from: dayName(midnight(last, 1 - n)),
    until: dayName(last),
    bucket: step,
    points: points.map(flows),
    lines: lines(points, of),
  }
}
