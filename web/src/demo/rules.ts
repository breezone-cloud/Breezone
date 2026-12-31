// What runs by itself in the demonstration's home: routines, automations, profiles, and what they
// tell of the day.
import type {
  Agenda,
  AgendaItem,
  Automation,
  AutomationInput,
  AutomationRun,
  ChargeProfileView,
  ChargeRulePlan,
  ChargeSegment,
  ChargingView,
  ComfortEffect,
  ComfortPlan,
  ComfortProfile,
  DeviceComfort,
  DeviceView,
  FeedEvent,
  Presence,
  Routine,
  SheddingView,
  SurplusView,
  Timer,
} from "@/lib/api"
import {
  chargesAtNight,
  dayName,
  flowsNow,
  ID,
  midnight,
  now,
  power,
} from "@/demo/energy"
import {
  act,
  command,
  devices,
  find,
  home,
  HOME,
  LAMPS,
  named,
  roomName,
  zoneAt,
} from "@/demo/home"
import { w } from "@/demo/words"

const H = 3600
const EVERY_DAY = [1, 2, 3, 4, 5, 6, 7]
const SUNRISE = 7.6
const SUNSET = 17.4

export const sun = () => {
  const m = midnight()
  const h = (now() - m) / H
  return {
    sunrise: m + SUNRISE * H,
    sunset: m + SUNSET * H,
    elevation:
      Math.round(
        26 * Math.sin(((h - SUNRISE) / (SUNSET - SUNRISE)) * Math.PI) * 10
      ) / 10,
    azimuth: Math.round((90 + ((h - 6) / 12) * 180 + 360) % 360),
  }
}
export const isDay = () => sun().elevation > 0

// ---------- Routines ----------

let nextId = 100
export const newId = () => nextId++

const zoneAction = (
  zone_id: number,
  cmd: object,
  delay_minutes: number | null = null
) => ({
  installation_id: HOME,
  system_id: 1,
  zone_id,
  ...cmd,
  delay_minutes,
})
const deviceAction = (
  device_id: number,
  trait: string,
  action: string,
  params: Record<string, unknown>
) => ({ device_id, trait, action, params })

const routine = (id: number, name: string, actions: Routine["actions"]) => ({
  id,
  name,
  enabled: true,
  actions,
  last_run_at: now() - (12 + id) * H,
  created_at: midnight(now(), -120),
  updated_at: midnight(now(), -30),
})

export const routines: Routine[] = [
  routine(1, w("Je pars", "Leaving", "Me voy"), [
    zoneAction(1, { on: false }),
    zoneAction(2, { on: false }),
    deviceAction(101, "light", "set", { on: false }),
    deviceAction(102, "light", "set", { on: false }),
    deviceAction(162, "media.player", "set", { playing: false }),
    deviceAction(165, "lock", "set", { locked: true }),
  ]),
  routine(2, w("Soirée", "Evening", "Noche"), [
    zoneAction(1, { on: true, setpoint: 21 }),
    deviceAction(111, "cover.position", "set", { position: 0 }),
    deviceAction(101, "light", "set", { on: true, brightness: 40 }),
    deviceAction(105, "light", "set", { on: true, color: "#ff8a5c" }),
  ]),
  routine(3, w("Film", "Movie", "Película"), [
    deviceAction(161, "media.tv", "set", { on: true }),
    deviceAction(101, "light", "set", { on: false }),
    deviceAction(105, "light", "set", { on: true, brightness: 20 }),
    deviceAction(111, "cover.position", "set", { position: 0 }),
  ]),
]

const ok = { ok: true, error: null }

export function runActions(actions: Routine["actions"]) {
  return actions
    .filter((a) => !a.delay_minutes)
    .map((a) => {
      if ("comfort" in a) return applyComfort(a.comfort.profile_id)
      if ("device_id" in a) {
        const d = find(a.device_id)
        if (d) act(d, a.trait, a.action, a.params)
        return ok
      }
      const z = zoneAt(a.system_id, a.zone_id)
      if (z)
        command(z, {
          on: a.on,
          setpoint: a.setpoint,
          mode: a.mode,
          speed: a.speed,
          sleep: a.sleep,
        })
      return ok
    })
}

// ---------- Automations ----------

type Words = { when: string[]; conditions?: string[]; then: string[] }

function automation(
  id: number,
  name: string,
  input: Partial<AutomationInput>,
  words: Words,
  more: Partial<Automation["status"]> = {},
  lastRun: number | null = null
): Automation {
  const and = w("et", "and", "y")
  return {
    id,
    name,
    enabled: true,
    triggers: [],
    match: "all",
    conditions: [],
    actions: [],
    else: [],
    mode: "single",
    over: [],
    ...input,
    summary: {
      when: words.when.join(` ${w("ou", "or", "o")} `),
      triggers: words.when,
      conditions: words.conditions ?? [],
      joined: and,
      actions: words.then,
      else: [],
      over: [],
    },
    status: {
      value: null,
      unit: null,
      holds: null,
      conditions: (words.conditions ?? []).map(() => true),
      next_at: null,
      running: false,
      ...more,
    },
    conflicts: [],
    priority: id,
    last_run_at: lastRun,
    last_reason: words.when[0],
    created_at: midnight(now(), -90),
    updated_at: midnight(now(), -20),
  }
}

/** Today at this hour, else tomorrow. */
const nextAt = (hour: number) => {
  const at = midnight() + hour * H
  return at > now() ? at : midnight(now(), 1) + hour * H
}
const lastAt = (hour: number) => nextAt(hour) - 24 * H
const SHUT = SUNSET + 0.5

export let automations: Automation[] = [
  automation(
    1,
    w(
      "Fermer les volets le soir",
      "Close the shutters in the evening",
      "Cerrar las persianas por la noche"
    ),
    {
      triggers: [
        { kind: "sun", event: "sunset", offset_minutes: 30, days: EVERY_DAY },
      ],
      actions: [
        {
          kind: "group",
          device_type: "shutter",
          trait: "cover.position",
          action: "set",
          params: { position: 0 },
        },
      ],
    },
    {
      when: [
        w(
          "30 min après le coucher du soleil",
          "30 min after sunset",
          "30 min después de la puesta de sol"
        ),
      ],
      then: [
        w(
          "Tous les volets : fermer",
          "All the shutters: close",
          "Todas las persianas: cerrar"
        ),
      ],
    },
    { next_at: nextAt(SHUT) },
    lastAt(SHUT)
  ),
  automation(
    2,
    w(
      "Chauffe-eau sur le surplus",
      "Water heater on the surplus",
      "Termo con el excedente"
    ),
    {
      triggers: [
        {
          kind: "measure",
          measure: { kind: "energy", flow: "export" },
          op: "above",
          value: 1500,
          for_minutes: 5,
        },
      ],
      actions: [
        {
          kind: "surplus",
          device_id: ID.waterHeater,
          enabled: true,
          power: 1800,
          min_on_minutes: 90,
          tolerance: 200,
        },
      ],
    },
    {
      when: [
        w(
          "Injection au réseau > 1 500 W pendant 5 min",
          "Export to the grid > 1,500 W for 5 min",
          "Inyección a la red > 1.500 W durante 5 min"
        ),
      ],
      then: [
        w(
          "Chauffe-eau : suivre le surplus solaire",
          "Water heater: follow the solar surplus",
          "Termo eléctrico: seguir el excedente solar"
        ),
      ],
    },
    { unit: "W" },
    lastAt(11.5)
  ),
  automation(
    3,
    w("Arrivée à la maison", "Coming home", "Llegada a casa"),
    {
      triggers: [{ kind: "presence", home: true }],
      conditions: [{ kind: "daylight", day: false }],
      actions: [
        {
          kind: "device",
          device_id: 101,
          trait: "light",
          action: "set",
          params: { on: true, brightness: 60 },
        },
        {
          kind: "device",
          device_id: 141,
          trait: "climate.zone",
          action: "set",
          params: { on: true, setpoint: 21 },
        },
      ],
    },
    {
      when: [
        w(
          "Le premier arrive à la maison",
          "The first one gets home",
          "El primero llega a casa"
        ),
      ],
      conditions: [w("Il fait nuit", "It is dark", "Es de noche")],
      then: [
        `${LAMPS.living} : ${w("allumée à 60 %", "on at 60%", "encendida al 60 %")}`,
        `${roomName(1)} : ${w("allumé, consigne 21°", "on, setpoint 21°", "encendido, consigna 21°")}`,
      ],
    },
    {},
    lastAt(18.4)
  ),
  automation(
    4,
    w(
      "Aspirer quand la maison est vide",
      "Vacuum when nobody is home",
      "Aspirar cuando no hay nadie"
    ),
    {
      triggers: [{ kind: "presence", home: false }],
      conditions: [
        { kind: "hours", from: "09:00", to: "18:00" },
        { kind: "days", days: [1, 3, 5] },
      ],
      actions: [
        {
          kind: "device",
          device_id: 164,
          trait: "vacuum",
          action: "start",
          params: {},
        },
      ],
    },
    {
      when: [
        w("Tout le monde est parti", "Everyone has left", "Todos se han ido"),
      ],
      conditions: [
        w(
          "Entre 09:00 et 18:00",
          "Between 09:00 and 18:00",
          "Entre las 09:00 y las 18:00"
        ),
        w(
          "Lundi, mercredi, vendredi",
          "Monday, Wednesday, Friday",
          "Lunes, miércoles, viernes"
        ),
      ],
      then: [w("Aspirateur : démarrer", "Vacuum: start", "Aspirador: iniciar")],
    },
    {},
    lastAt(9.2)
  ),
  automation(
    5,
    w("Alerte fuite d'eau", "Water leak alert", "Alerta de fuga de agua"),
    {
      triggers: [
        {
          kind: "state",
          device_id: 176,
          field: "leak",
          value: true,
          for_minutes: 0,
        },
      ],
      actions: [
        {
          kind: "notify",
          message: w(
            "De l'eau sous l'évier de la cuisine",
            "Water under the kitchen sink",
            "Agua bajo el fregadero de la cocina"
          ),
        },
      ],
    },
    {
      when: [
        w(
          "Fuite sous l'évier : fuite d'eau",
          "Leak under the sink: water leak",
          "Fuga bajo el fregadero: fuga de agua"
        ),
      ],
      then: [w("Notifier la maison", "Notify the home", "Avisar a la casa")],
    }
  ),
  automation(
    6,
    w(
      "Confort le matin et le soir",
      "Comfort in the morning and evening",
      "Confort por la mañana y la noche"
    ),
    {
      triggers: [
        { kind: "time", time: "06:30", days: EVERY_DAY },
        { kind: "time", time: "17:30", days: EVERY_DAY },
      ],
      actions: [{ kind: "comfort", profile_id: 1, room_id: null }],
    },
    {
      when: [
        w(
          "tous les jours à 06:30",
          "every day at 06:30",
          "todos los días a las 06:30"
        ),
        w(
          "tous les jours à 17:30",
          "every day at 17:30",
          "todos los días a las 17:30"
        ),
      ],
      then: [
        w(
          "Suivre le profil Confort",
          "Follow the Comfort profile",
          "Seguir el perfil Confort"
        ),
      ],
    },
    { next_at: Math.min(nextAt(6.5), nextAt(17.5)) },
    Math.max(lastAt(6.5), lastAt(17.5))
  ),
  automation(
    7,
    w(
      "Éco la journée et la nuit",
      "Eco during the day and at night",
      "Eco de día y de noche"
    ),
    {
      triggers: [
        { kind: "time", time: "08:30", days: EVERY_DAY },
        { kind: "time", time: "22:30", days: EVERY_DAY },
      ],
      actions: [{ kind: "comfort", profile_id: 2, room_id: null }],
    },
    {
      when: [
        w(
          "tous les jours à 08:30",
          "every day at 08:30",
          "todos los días a las 08:30"
        ),
        w(
          "tous les jours à 22:30",
          "every day at 22:30",
          "todos los días a las 22:30"
        ),
      ],
      then: [
        w(
          "Suivre le profil Éco",
          "Follow the Eco profile",
          "Seguir el perfil Eco"
        ),
      ],
    },
    { next_at: Math.min(nextAt(8.5), nextAt(22.5)) },
    Math.max(lastAt(8.5), lastAt(22.5))
  ),
  automation(
    8,
    w(
      "Voiture : solaire le jour, heures creuses la nuit",
      "Car: solar by day, off-peak at night",
      "Coche: solar de día, horas valle de noche"
    ),
    {
      triggers: [
        { kind: "time", time: "07:00", days: EVERY_DAY },
        { kind: "time", time: "22:00", days: EVERY_DAY },
      ],
      conditions: [{ kind: "hours", from: "22:00", to: "07:00" }],
      actions: [
        { kind: "charger_profile", device_id: ID.charger, profile_id: 1 },
      ],
      else: [
        {
          kind: "charger_profile",
          device_id: ID.charger,
          profile_id: null,
          mode: "solar",
        },
      ],
    },
    {
      when: [
        w(
          "tous les jours à 07:00",
          "every day at 07:00",
          "todos los días a las 07:00"
        ),
        w(
          "tous les jours à 22:00",
          "every day at 22:00",
          "todos los días a las 22:00"
        ),
      ],
      conditions: [
        w(
          "Entre 22:00 et 07:00",
          "Between 22:00 and 07:00",
          "Entre las 22:00 y las 07:00"
        ),
      ],
      then: [
        w(
          "Borne de recharge : profil Nuit",
          "Car charger: Night profile",
          "Cargador: perfil Noche"
        ),
      ],
    },
    { next_at: Math.min(nextAt(7), nextAt(22)) },
    Math.max(lastAt(7), lastAt(22))
  ),
]

export const dropAutomation = (id: number) => {
  automations = automations.filter((a) => a.id !== id)
}
export const orderAutomations = (ids: number[]) => {
  automations = [...automations].sort(
    (a, b) => ids.indexOf(a.id) - ids.indexOf(b.id)
  )
  automations.forEach((a, i) => (a.priority = i + 1))
}
export const automationsNow = () =>
  automations.map((a) =>
    a.id === 2
      ? {
          ...a,
          status: { ...a.status, value: Math.max(0, -flowsNow().grid) },
        }
      : a
  )

export function runAutomation(a: Automation) {
  for (const s of a.actions) {
    if (s.kind === "device") {
      const d = find(s.device_id)
      if (d) act(d, s.trait, s.action, s.params)
    } else if (s.kind === "group")
      for (const d of devices.filter(
        (x) => x.kind === s.device_type && !x.apart
      ))
        act(d, s.trait, s.action, s.params)
    else if (s.kind === "comfort") applyComfort(s.profile_id)
  }
  a.last_run_at = now()
}

export const runs = (a: Automation): AutomationRun[] =>
  a.last_run_at
    ? [0, 1, 2].map((i) => ({
        started_at: a.last_run_at! - i * 24 * H,
        finished_at: a.last_run_at! - i * 24 * H + 2,
        branch: "then",
        reason: a.summary.triggers[0],
        ended: "done",
        steps: a.summary.actions.map((what) => ({
          what,
          ok: true,
          error: null,
        })),
      }))
    : []

const ref = (a: Automation) => ({ id: a.id, name: a.name })
const rule = (id: number) => automations.find((a) => a.id === id)
const refs = (...ids: number[]) =>
  ids.flatMap((id) => {
    const a = rule(id)
    return a ? [ref(a)] : []
  })

// ---------- The comfort profiles ----------

export let profiles: ComfortProfile[] = [
  {
    id: 1,
    name: w("Confort", "Comfort", "Confort"),
    color: "#f59e0b",
    mode: "heat",
    heat: 20.5,
    cool: 25,
    heater: "comfort",
    rooms: [{ room_id: 3, heat: 18.5 }],
    automations: [],
    scenes: [],
  },
  {
    id: 2,
    name: w("Éco", "Eco", "Eco"),
    color: "#22c55e",
    mode: "heat",
    heat: 18,
    cool: 27,
    heater: "eco",
    rooms: [],
    automations: [],
    scenes: [],
  },
  {
    id: 3,
    name: w("Absence", "Away", "Ausencia"),
    color: "#64748b",
    mode: "heat",
    heat: 16,
    cool: "off",
    heater: "frost",
    rooms: [],
    automations: [],
    scenes: [],
  },
]
export const setProfiles = (list: ComfortProfile[]) => (profiles = list)
export const profilesNow = () =>
  profiles.map((p) => ({
    ...p,
    automations: p.id === 1 ? refs(6) : p.id === 2 ? refs(7) : [],
  }))

const DAY_COMFORT: [number, number, number][] = [
  [0, 390, 2],
  [390, 510, 1],
  [510, 1050, 2],
  [1050, 1350, 1],
  [1350, 1440, 2],
]
const comfort = (profile_id: number): ComfortEffect => ({
  mode: "comfort",
  profile_id,
})
const plannedNow = () => {
  const minute = (now() - midnight()) / 60
  return DAY_COMFORT.find(([a, b]) => minute >= a && minute < b)?.[2] ?? 2
}

export function applyComfort(id: number | null) {
  const p = profiles.find((x) => x.id === (id ?? plannedNow()))
  for (const z of home.zones)
    if (p && z.on && typeof p.heat === "number") {
      const room = p.rooms.find((r) => roomName(r.room_id) === z.name)
      command(z, {
        setpoint: typeof room?.heat === "number" ? room.heat : p.heat,
      })
    }
  for (const d of devices)
    if (p?.heater && d.kind === "climate.heater")
      act(d, "climate.heater", "set", { mode: p.heater })
  return ok
}

export const comfortPlan = (): ComfortPlan => ({
  week: [
    {
      days: EVERY_DAY,
      segments: DAY_COMFORT.map(([start, end, p]) => ({
        start,
        end,
        effect: comfort(p),
      })),
    },
  ],
  automations: automations
    .filter((a) => a.id === 6 || a.id === 7)
    .map((a) => ({
      id: a.id,
      name: a.name,
      enabled: a.enabled,
      summary: { ...a.summary, over: [] },
      placed: true,
    })),
})

export function deviceComfort(): DeviceComfort {
  const days = [0, 1, 2].map((i) => {
    const start = midnight(now(), i)
    return {
      day: dayName(start),
      color: null,
      segments: DAY_COMFORT.map(([a, b, p]) => ({
        start: start + a * 60,
        end: start + b * 60,
        effect: comfort(p),
        automation_id: p === 1 ? 6 : 7,
      })),
    }
  })
  const next = days
    .flatMap((d) => d.segments)
    .find(
      (s, i, all) =>
        s.start > now() && all[i - 1]?.automation_id !== s.automation_id
    )
  return {
    profiles: profiles.map(({ id, name, color }) => ({ id, name, color })),
    own_schedule: false,
    days,
    next: next
      ? {
          at: next.start,
          effect: next.effect,
          automation: refs(next.automation_id)[0] ?? null,
        }
      : null,
    automations: refs(6, 7),
  }
}

// ---------- The charger ----------

export let chargeProfiles: ChargeProfileView[] = [
  {
    id: 1,
    name: w("Nuit", "Night", "Noche"),
    kw: 7.4,
    color: "#6366f1",
    automations: [],
  },
  {
    id: 2,
    name: w("Doux", "Gentle", "Suave"),
    kw: 3.7,
    color: "#22c55e",
    automations: [],
  },
]
export const setChargeProfiles = (list: ChargeProfileView[]) =>
  (chargeProfiles = list)
export const chargeProfilesNow = () =>
  chargeProfiles.map((p) => ({ ...p, automations: p.id === 1 ? refs(8) : [] }))

const NIGHT = { mode: "profile", profile_id: 1 } as const
const SOLAR = { mode: "solar" } as const
const DAY_CHARGE = [
  { start: 0, end: 420, effect: NIGHT },
  { start: 420, end: 1320, effect: SOLAR },
  { start: 1320, end: 1440, effect: NIGHT },
]

export const chargeAutomations = (): ChargeRulePlan[] =>
  automations
    .filter((a) => a.id === 8)
    .map((a) => ({
      ...ref(a),
      enabled: a.enabled,
      summary: { ...a.summary, over: [] },
      devices: [{ id: ID.charger, name: named(ID.charger).name }],
      paused: false,
      placed: true,
      assumed: false,
      bars: [
        {
          device_id: ID.charger,
          kind: null,
          label: "",
          color: null,
          others: false,
          segments: DAY_CHARGE,
        },
      ],
    }))

let chargeNow: ChargingView["now"] = null
let takesCurrent = false
export const setTakesCurrent = (on: boolean) => (takesCurrent = on)

export function startCharge(input: {
  kw?: number
  until?: number
  kwh?: number
}) {
  const kw = input.kw ?? 7.4
  const amps = Math.round((kw * 1000) / 230)
  chargeNow = {
    amps,
    kw,
    until: input.until ?? null,
    kwh: input.kwh ?? null,
    left_kwh: input.kwh ?? null,
  }
  act(find(ID.charger)!, "ev.charger", "start", { limit: amps })
}
export function stopCharge() {
  chargeNow = null
  act(find(ID.charger)!, "ev.charger", "stop", {})
}

export function charging(): ChargingView {
  const night =
    !isDay() && (now() - midnight() < 7 * H || now() - midnight() > 22 * H)
  const watts = power(ID.charger)
  const days = [0, 1, 2].map((i) => {
    const start = midnight(now(), i)
    return {
      day: dayName(start),
      color: null,
      segments: DAY_CHARGE.map((s): ChargeSegment => ({
        start: start + s.start * 60,
        end: start + s.end * 60,
        effect: s.effect,
        automation_id: 8,
      })),
    }
  })
  const next = days
    .flatMap((d) => d.segments)
    .find((s) => s.start > now() && s.effect?.mode === "profile")
  return {
    mode: night ? "profile" : "solar",
    profile_id: night ? 1 : null,
    automation: refs(8)[0] ?? null,
    profiles: chargeProfiles.map(({ id, name, kw, color }) => ({
      id,
      name,
      kw,
      color,
    })),
    own_schedule: false,
    takes_current: takesCurrent,
    now: chargeNow,
    status: chargeNow
      ? {
          state: "now",
          reason: w(
            "Charge demandée maintenant",
            "Charge asked now",
            "Carga pedida ahora"
          ),
        }
      : watts > 0 && night
        ? {
            state: "charging",
            reason: w(
              "Charge au profil Nuit",
              "Charging with the Night profile",
              "Carga con el perfil Noche"
            ),
          }
        : watts > 0
          ? {
              state: "solar",
              reason: w(
                "Charge sur le surplus solaire",
                "Charging on the solar surplus",
                "Carga con el excedente solar"
              ),
            }
          : night
            ? {
                state: "waiting",
                reason: w(
                  "La voiture ne demande rien",
                  "The car asks for nothing",
                  "El coche no pide nada"
                ),
              }
            : {
                state: "waiting",
                reason: w(
                  "Attend assez de surplus solaire",
                  "Waiting for enough solar surplus",
                  "Espera suficiente excedente solar"
                ),
              },
    next:
      next?.effect && !chargeNow
        ? {
            start: next.start,
            end: next.start + 9 * H,
            effect: next.effect,
            kw: 7.4,
            automation: refs(8)[0] ?? null,
          }
        : null,
    days,
    automations: refs(8),
    can_control: true,
  }
}

export function surplus(): SurplusView {
  const sunny = (id: number) =>
    power(id) > 0 && !(id === ID.charger && chargesAtNight(now()))
  const load = (id: number, auto: number, kind: "charger" | "relay") => ({
    device_id: id,
    name: named(id).name,
    kind,
    automation_id: auto,
    automation: rule(auto)?.name ?? null,
    priority: auto,
    power: kind === "relay" ? 1800 : null,
    min_on_minutes: kind === "relay" ? 90 : 0,
    tolerance: 200,
    mode: null,
    setpoint: null,
    solar: kind === "charger" ? {} : null,
    status: {
      state: sunny(id) ? ("solar" as const) : ("waiting" as const),
      amps: kind === "charger" ? Math.round(power(id) / 230) || null : null,
      power: power(id),
      text: sunny(id)
        ? w(
            "Sur le surplus solaire",
            "On the solar surplus",
            "Con el excedente solar"
          )
        : w(
            "Attend assez de surplus",
            "Waiting for enough surplus",
            "Espera suficiente excedente"
          ),
    },
  })
  return {
    meter: true,
    export: -flowsNow().grid,
    loads: [load(ID.waterHeater, 2, "relay"), load(ID.charger, 8, "charger")],
  }
}

let shedded = { enabled: true, threshold: 90 }
export const setShedding = (b: { enabled: boolean; threshold?: number }) =>
  (shedded = { ...shedded, ...b })

export function shedding(): SheddingView {
  const heater = (d: DeviceView) => ({
    device_id: d.id,
    name: d.name,
    room_id: d.room_id,
    kind: "heater" as const,
    action: "eco" as const,
    state: power(d.id) > 0 ? ("ready" as const) : ("idle" as const),
    power: power(d.id),
  })
  return {
    ...shedded,
    restore: 80,
    power_kva: 9,
    installation_id: HOME,
    meter: true,
    grid: flowsNow().grid,
    devices: devices.filter((d) => d.kind === "climate.heater").map(heater),
    candidates: [
      {
        device_id: ID.waterHeater,
        name: named(ID.waterHeater).name,
        room_id: named(ID.waterHeater).room_id,
        kind: "relay",
        action: null,
        state: "idle",
        power: power(ID.waterHeater),
      },
    ],
    holds: [],
    journal: [],
    windows: [],
  }
}

// ---------- The day ----------

export let timers: Timer[] = []
export const setTimers = (list: Timer[]) => (timers = list)

export function agenda(date: string | null, count: number): Agenda {
  const from = date ? new Date(`${date}T00:00`).getTime() / 1000 : midnight()
  const items: AgendaItem[] = []
  for (let i = 0; i < count; i++) {
    const day = midnight(from, i)
    const add = (
      id: number,
      hour: number,
      trigger: AgendaItem["trigger"],
      types: string[],
      ids: number[]
    ) => {
      const a = rule(id)
      if (!a?.enabled) return
      const at = day + hour * H
      items.push({
        source: "automation",
        id,
        name: a.name,
        at,
        until: null,
        done: at <= now(),
        trigger,
        types,
        scene: null,
        devices: ids,
        installations: [],
      })
    }
    const zones = [141, 142, 143, 144, 145]
    add(6, 6.5, "time", ["climate"], zones)
    add(8, 7, "time", ["charger"], [ID.charger])
    add(7, 8.5, "time", ["climate"], zones)
    add(6, 17.5, "time", ["climate"], zones)
    add(1, SHUT, "sun", ["shutter"], [111, 112, 113, 114])
    add(8, 22, "time", ["charger"], [ID.charger])
    add(7, 22.5, "time", ["climate"], zones)
  }
  return { from, to: midnight(from, count) - 1, items }
}

export let presence: Presence = {
  me: true,
  someone_home: true,
  people: [
    { user_id: 1, username: "demo", home: true, changed_at: now() - 3 * H },
    { user_id: 2, username: "Camille", home: false, changed_at: now() - 2 * H },
  ],
}
export function setPresence(home: boolean) {
  const people = presence.people.map((p) =>
    p.user_id === 1 ? { ...p, home, changed_at: now() } : p
  )
  presence = { me: home, someone_home: people.some((p) => p.home), people }
  return presence
}

let eventId = 50
const event = (
  hoursAgo: number,
  kind: FeedEvent["kind"],
  message: string,
  actor: string | null = null
): FeedEvent => ({
  id: eventId--,
  ts: Math.round(now() - hoursAgo * H),
  kind,
  level: "info",
  installation_id: null,
  actor,
  message,
  data: null,
})
export const events: FeedEvent[] = [
  event(
    0.4,
    "command",
    w(
      "Lampe du salon allumée à 70 %",
      "Living room lamp on at 70%",
      "Lámpara del salón encendida al 70 %"
    ),
    "demo"
  ),
  event(
    2,
    "presence",
    w(
      "Camille est partie de la maison",
      "Camille left home",
      "Camille ha salido de casa"
    )
  ),
  event(3.1, "automation", rule(7)!.name),
  event(5.2, "automation", rule(6)!.name),
  event(
    9,
    "notification",
    w(
      "Demain : sortir le bac jaune",
      "Tomorrow: put out the recycling bin",
      "Mañana: sacar el contenedor amarillo"
    )
  ),
  event(
    14,
    "routine",
    w(
      "Routine « Soirée » lancée",
      "Routine “Evening” run",
      "Rutina «Noche» iniciada"
    ),
    "Camille"
  ),
  event(15.5, "automation", rule(1)!.name),
  event(
    26,
    "command",
    w(
      "Porte d'entrée verrouillée",
      "Front door locked",
      "Puerta de entrada cerrada"
    ),
    "Camille"
  ),
]
