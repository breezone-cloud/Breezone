// The home of the demonstration: its rooms, its zones and one device of each kind, kept in the
// page. What the visitor changes lasts until it is reloaded.
import type {
  DeviceView,
  Installation,
  Room,
  Zone,
  ZoneCommand,
  DeviceInput,
} from "@/lib/api"
import {
  choosePower,
  dayName,
  energyToday,
  flowsAt,
  flowsNow,
  hourOf,
  ID,
  midnight,
  now,
  power,
  r1,
  solar,
} from "@/demo/energy"
import { cover } from "@/demo/pictures"
import { w } from "@/demo/words"

export const HOME = 1

const LIVING = 1
const OFFICE = 2
const BEDROOM = 3
const KITCHEN = 4
const BATHROOM = 5
const GARAGE = 6
const BEDROOM2 = 7
const DRESSING = 8
const HALL = 9
const GARDEN = 10

const names: [number, string][] = [
  [LIVING, w("Salon", "Living room", "Salón")],
  [KITCHEN, w("Cuisine", "Kitchen", "Cocina")],
  [HALL, w("Entrée", "Hall", "Entrada")],
  [OFFICE, w("Bureau", "Office", "Despacho")],
  [BEDROOM, w("Chambre 1", "Bedroom 1", "Dormitorio 1")],
  [BEDROOM2, w("Chambre 2", "Bedroom 2", "Dormitorio 2")],
  [BATHROOM, w("Salle de bains", "Bathroom", "Baño")],
  [DRESSING, w("Dressing", "Dressing room", "Vestidor")],
  [GARAGE, w("Garage", "Garage", "Garaje")],
  [GARDEN, w("Jardin", "Garden", "Jardín")],
]

export let rooms: Room[] = names.map(([id, name], position) => ({
  id,
  name,
  position,
  created_at: midnight(now(), -200),
  icon: null,
}))
export const roomName = (id: number) =>
  rooms.find((r) => r.id === id)?.name ?? ""

export function saveRoom(
  id: number | null,
  input: { name: string; position: number; icon?: string | null }
) {
  const old = rooms.find((r) => r.id === id)
  const room: Room = {
    id: old?.id ?? Math.max(0, ...rooms.map((r) => r.id)) + 1,
    created_at: old?.created_at ?? now(),
    name: input.name,
    position: input.position,
    icon: input.icon === undefined ? (old?.icon ?? null) : input.icon,
  }
  rooms = [...rooms.filter((r) => r.id !== room.id), room].sort(
    (a, b) => a.position - b.position
  )
  return room
}

export function removeRoom(id: number) {
  rooms = rooms.filter((r) => r.id !== id)
  for (const d of devices) if (d.room_id === id) d.room_id = null
}

// ---------- The zones ----------

const UP = w("Étage", "Upstairs", "Planta alta")
const DOWN = w("Rez-de-chaussée", "Ground floor", "Planta baja")

const zone = (
  zone_id: number,
  room: number,
  group: string,
  on: boolean,
  room_temp: number,
  setpoint: number,
  humidity: number,
  air?: "good" | "regular"
): Zone => ({
  installation_id: HOME,
  system_id: 1,
  zone_id,
  name: roomName(room),
  airzone_name: roomName(room),
  group,
  position: zone_id,
  on,
  room_temp,
  humidity,
  setpoint,
  min_temp: 15,
  max_temp: 30,
  step: 0.5,
  units: "celsius",
  mode: "heating",
  modes: ["stop", "cooling", "heating", "fan", "dry"],
  is_master: zone_id === 1,
  speed: 0,
  speeds: [0, 1, 2, 3],
  sleep: 0,
  double_setpoint: false,
  cool_setpoint: null,
  heat_setpoint: null,
  demand: on && room_temp < setpoint,
  air_quality: air
    ? {
        level: air,
        value: air === "good" ? 1 : 2,
        mode: "auto",
        threshold_low: 25,
        threshold_high: 50,
      }
    : null,
  battery_low: false,
  errors: [],
  controllable: true,
})

export const home: Installation = {
  id: HOME,
  name: w("Maison", "Home", "Casa"),
  location: "Annecy, Haute-Savoie",
  country: "FR",
  host: "192.0.2.10",
  port: 3000,
  enabled: true,
  access: "local",
  controllable: true,
  rights: { zones: true, routines: true, schedules: true, admin: true },
  record_demand: true,
  airzone: true,
  connection: {
    state: "online",
    last_seen: now(),
    last_error: null,
    latency_ms: 4,
  },
  zones: [
    zone(1, LIVING, DOWN, true, 19.6, 20, 41, "good"),
    zone(2, OFFICE, DOWN, true, 19.1, 19.5, 46, "regular"),
    zone(3, BEDROOM, UP, true, 18.2, 18.5, 45),
    zone(4, BEDROOM2, UP, false, 17.1, 18, 52),
    zone(5, DRESSING, UP, false, 16.4, 17, 55),
  ],
}

export const zoneAt = (system: number, id: number) =>
  home.zones.find((z) => z.system_id === system && z.zone_id === id)

/** Applies a command to a zone; the mode is that of the whole system, as on the real one. */
export function command(z: Zone, cmd: ZoneCommand) {
  const { mode, setpoint, ...others } = cmd
  Object.assign(
    z,
    Object.fromEntries(Object.entries(others).filter(([, v]) => v != null))
  )
  if (setpoint != null) z.setpoint = Math.min(30, Math.max(15, setpoint))
  if (mode) for (const x of home.zones) x.mode = mode
  heat(z)
  return z
}

const heat = (z: Zone) => {
  const missing = (z.setpoint ?? 0) - (z.room_temp ?? 0)
  z.demand =
    z.on &&
    ((z.mode === "heating" && missing > 0.05) ||
      (z.mode === "cooling" && missing < -0.05))
}

/** The rooms go slowly to their setpoint, or cool down. */
export function tick() {
  home.connection.last_seen = now()
  for (const z of home.zones) {
    const temp = z.room_temp ?? 18
    const target = z.on && z.mode !== "stop" ? (z.setpoint ?? temp) : 16
    z.room_temp = r1(
      temp + (target - temp) * 0.06 + (Math.random() - 0.5) * 0.06
    )
    heat(z)
  }
}

// ---------- The devices ----------

type State = Record<string, unknown>

export const SOURCES = [
  ["hue", w("Pont Hue", "Hue bridge", "Puente Hue"), "BSB002"],
  ["homekit", w("Volets", "Shutters", "Persianas"), null],
  [
    "shelly",
    w("Tableau électrique", "Electrical panel", "Cuadro eléctrico"),
    "Pro 3EM",
  ],
  ["trydan", w("Borne de recharge", "Car charger", "Cargador"), "V2C Trydan"],
  ["renson", w("VMC", "Ventilation", "Ventilación"), "Healthbox 3.0"],
  ["hoymiles", w("Onduleur", "Inverter", "Inversor"), "HMT-2250"],
  ["zigbee2mqtt", "Zigbee", null],
  ["sonos", w("Enceintes", "Speakers", "Altavoces"), "Sonos One"],
  ["androidtv", w("Téléviseur", "TV", "Televisor"), "Google TV"],
  ["roborock", "Roborock", "S8"],
  ["nuki", "Nuki", "Smart Lock"],
  ["reolink", w("Caméras", "Cameras", "Cámaras"), "RLC-810A"],
  ["heatzy", w("Radiateurs", "Heaters", "Radiadores"), null],
  [
    "forecast_solar",
    w("Prévision solaire", "Solar forecast", "Previsión solar"),
    null,
  ],
  [
    "waste",
    w("Collecte des déchets", "Waste collection", "Recogida de residuos"),
    null,
  ],
  ["ambiance", w("Ambiance", "Ambience", "Ambiente"), null],
] as const
type Driver = (typeof SOURCES)[number][0]
export const sourceId = (driver: string) =>
  SOURCES.findIndex(([d]) => d === driver) + 1

function device(
  id: number,
  kind: string,
  traits: string[],
  source: Driver,
  name: string,
  room_id: number | null,
  state: State,
  more: Partial<DeviceView> = {}
): DeviceView {
  return {
    id,
    kind,
    traits: traits.map((t) => `${t}@1`),
    source,
    source_id: sourceId(source),
    installation_id: null,
    reference: `demo-${id}`,
    name,
    room_id,
    role: null,
    measures: { device_id: null, room_id: null, label: null },
    position: id,
    available: true,
    state,
    can_control: true,
    usage: null,
    keep_on: false,
    auto_off: null,
    favorite: false,
    apart: false,
    ...more,
  }
}

const white = (on: boolean, brightness: number, color_temp: number): State => ({
  on,
  brightness,
  mode: "white",
  color_temp,
  color_temp_min: 2000,
  color_temp_max: 6500,
  reachable: true,
})
const colored = (on: boolean, brightness: number, color: string): State => ({
  ...white(on, brightness, 2700),
  mode: "color",
  color,
})
const open = (position: number): State => ({
  position,
  target: position,
  moving: "stopped",
  stoppable: true,
})

const PLAYLIST = [
  { title: w("Rosée du matin", "Morning dew", "Rocío"), secs: 214, hue: 28 },
  {
    title: w("Lac en hiver", "Winter lake", "Lago en invierno"),
    secs: 187,
    hue: 205,
  },
  { title: w("Terrasse", "Terrace", "Terraza"), secs: 243, hue: 330 },
  {
    title: w("Dernier train", "Last train", "Último tren"),
    secs: 198,
    hue: 265,
  },
]
const ARTIST = "Les Hautes Terres"
const ALBUM = w("Quatre saisons", "Four seasons", "Cuatro estaciones")
export const FAVORITES = [
  w("Playlist du matin", "Morning playlist", "Lista de la mañana"),
  "Jazz",
  w("Soirée", "Evening", "Noche"),
]

const player = (playing: boolean, volume: number, track: number): State => ({
  playing,
  volume,
  ...song(track),
  source: "music",
  favorites: FAVORITES,
  favorite_arts: [cover(150), cover(45), cover(280)],
  shuffle: false,
  repeat: "all",
  bass: 0,
  treble: 0,
  loudness: false,
  queue: PLAYLIST.map((s) => s.title),
  track_position: 41,
})
const song = (track: number): State => ({
  track,
  title: PLAYLIST[track - 1].title,
  artist: ARTIST,
  album: ALBUM,
  art: cover(PLAYLIST[track - 1].hue),
  track_position: 0,
  track_duration: PLAYLIST[track - 1].secs,
})

const speaker = (state: State): State => ({
  ...state,
  muted: false,
  group: null,
  grouped: false,
  speakers: [],
  model: "Sonos One",
})

export const LAMPS = {
  living: w("Lampe du salon", "Living room lamp", "Lámpara del salón"),
  strip: w("Ruban de la télé", "TV light strip", "Tira de la tele"),
  kitchen: w(
    "Suspension de la cuisine",
    "Kitchen pendant",
    "Colgante de la cocina"
  ),
}
const SPEAKERS = {
  living: w("Enceinte du salon", "Living room speaker", "Altavoz del salón"),
  kitchen: w(
    "Enceinte de la cuisine",
    "Kitchen speaker",
    "Altavoz de la cocina"
  ),
}

const deck = (state: State, room: number | null): State => ({
  ...state,
  rooms: room ? [String(room)] : [],
  speakers: Object.values(SPEAKERS),
  zone_speakers: room === LIVING ? [SPEAKERS.living] : [],
  deck_lights: room ? [LAMPS.living, LAMPS.strip] : [],
  lights: Object.values(LAMPS),
  sync: false,
  light_color: "#ffb46b",
  light_brightness: 70,
  light_effect: "fixed",
  light_speed: "medium",
  light_colors: [],
  light_offset: 0,
})
const pads = (labels: string[]): State => ({
  buttons: 8,
  labels: [...labels, ...Array(8 - labels.length).fill("")],
  colors: ["#ffb46b", "#5d8dff", "#5be08a", ...Array(5).fill("")].map((c, i) =>
    i < labels.length ? c : ""
  ),
})

const zoneDevice = (z: Zone, room: number): DeviceView => ({
  ...device(
    140 + z.zone_id,
    "climate.zone",
    ["climate.zone"],
    "hue",
    z.name,
    room,
    {}
  ),
  source: "airzone",
  source_id: null,
  installation_id: HOME,
  reference: { system_id: z.system_id, zone_id: z.zone_id },
})
const INVERTER = "1121A0"
const PANELS = 10
/** The share of the production a panel gives: they do not all see the sun the same way. */
const panelShare = (id: number) => (1 - ((id * 7) % 5) * 0.02) / PANELS
const TV_APPS = ["Netflix", "YouTube", "Arte", "Plex"]

export const devices: DeviceView[] = [
  ...home.zones.map((z, i) =>
    zoneDevice(z, [LIVING, OFFICE, BEDROOM, BEDROOM2, DRESSING][i])
  ),
  device(
    101,
    "light",
    ["light"],
    "hue",
    LAMPS.living,
    LIVING,
    colored(true, 70, "#ffb35c"),
    { favorite: true }
  ),
  device(
    105,
    "light",
    ["light"],
    "hue",
    LAMPS.strip,
    LIVING,
    colored(true, 45, "#5d68ff")
  ),
  device(
    102,
    "light",
    ["light"],
    "hue",
    LAMPS.kitchen,
    KITCHEN,
    white(true, 85, 3000)
  ),
  device(
    103,
    "light",
    ["light"],
    "hue",
    w("Chevet", "Bedside lamp", "Mesita"),
    BEDROOM,
    white(false, 40, 2400)
  ),
  device(
    104,
    "light",
    ["light"],
    "hue",
    w("Lampe de bureau", "Desk lamp", "Lámpara de escritorio"),
    OFFICE,
    white(true, 100, 4500)
  ),
  device(
    106,
    "light",
    ["light"],
    "zigbee2mqtt",
    w("Borne du jardin", "Garden light", "Luz del jardín"),
    GARDEN,
    white(false, 60, 2700)
  ),
  device(
    111,
    "shutter",
    ["cover.position"],
    "homekit",
    w("Volet du salon", "Living room shutter", "Persiana del salón"),
    LIVING,
    open(100)
  ),
  device(
    112,
    "shutter",
    ["cover.position"],
    "homekit",
    w("Volet de la cuisine", "Kitchen shutter", "Persiana de la cocina"),
    KITCHEN,
    open(60)
  ),
  device(
    113,
    "shutter",
    ["cover.position"],
    "homekit",
    w("Volet de la chambre", "Bedroom shutter", "Persiana del dormitorio"),
    BEDROOM,
    open(0)
  ),
  device(
    114,
    "shutter",
    ["cover.position"],
    "homekit",
    w("Volet du bureau", "Office shutter", "Persiana del despacho"),
    OFFICE,
    open(100)
  ),
  device(
    115,
    "garage",
    ["cover.position"],
    "homekit",
    w("Porte du garage", "Garage door", "Puerta del garaje"),
    GARAGE,
    open(0),
    { apart: true }
  ),
  device(
    ID.grid,
    "energy.power",
    ["energy.power", "energy.meter"],
    "shelly",
    w("Compteur général", "Main meter", "Contador general"),
    GARAGE,
    {},
    { role: "grid" }
  ),
  device(
    ID.waterHeater,
    "switch.relay",
    ["switch.relay", "energy.power"],
    "shelly",
    w("Chauffe-eau", "Water heater", "Termo eléctrico"),
    GARAGE,
    {},
    { role: "consumption", usage: "heater" }
  ),
  device(
    ID.charger,
    "ev.charger",
    ["ev.charger", "energy.power"],
    "trydan",
    w("Borne de recharge", "Car charger", "Cargador"),
    GARAGE,
    {
      paused: false,
      locked: false,
      limit: 16,
      limit_min: 6,
      limit_max: 32,
      phases: 1,
      auto_limit: true,
    }
  ),
  device(
    ID.inverter,
    "solar.inverter",
    ["energy.power", "solar.inverter"],
    "hoymiles",
    w("Onduleur solaire", "Solar inverter", "Inversor solar"),
    GARAGE,
    {},
    { role: "solar", reference: `inv:${INVERTER}` }
  ),
  device(
    ID.battery,
    "energy.battery",
    ["energy.power", "energy.battery"],
    "hoymiles",
    w("Batterie", "Battery", "Batería"),
    GARAGE,
    {},
    { role: "battery" }
  ),
  ...Array.from({ length: PANELS }, (_, i) => i + 1).map((n) =>
    device(
      190 + n,
      "solar.panel",
      ["solar.panel"],
      "hoymiles",
      w(`Panneau ${n}`, `Panel ${n}`, `Panel ${n}`),
      null,
      {},
      { reference: `pv:${INVERTER}:${n}` }
    )
  ),
  device(
    129,
    "solar.forecast",
    ["solar.forecast"],
    "forecast_solar",
    w("Prévision solaire", "Solar forecast", "Previsión solar"),
    null,
    {}
  ),
  device(
    ID.washer,
    "switch.relay",
    ["switch.relay", "energy.power"],
    "zigbee2mqtt",
    w("Lave-linge", "Washing machine", "Lavadora"),
    GARAGE,
    { on: true },
    { role: "consumption", usage: "appliance" }
  ),
  device(
    ID.tvPlug,
    "switch.relay",
    ["switch.relay", "energy.power"],
    "zigbee2mqtt",
    w("Prise de la télé", "TV plug", "Enchufe de la tele"),
    LIVING,
    { on: true },
    { role: "consumption", usage: "media" }
  ),
  device(
    ID.fridge,
    "switch.relay",
    ["switch.relay", "energy.power"],
    "zigbee2mqtt",
    w("Réfrigérateur", "Fridge", "Frigorífico"),
    KITCHEN,
    { on: true },
    { role: "consumption", usage: "fridge", keep_on: true }
  ),
  device(
    ID.bathHeater,
    "climate.heater",
    ["climate.heater", "energy.power"],
    "heatzy",
    w("Sèche-serviettes", "Towel rail", "Toallero"),
    BATHROOM,
    { mode: "eco", modes: ["comfort", "eco", "frost", "off"] },
    { role: "consumption" }
  ),
  device(
    ID.bedroomHeater,
    "climate.heater",
    ["climate.heater", "energy.power"],
    "heatzy",
    w(
      "Radiateur de la chambre 2",
      "Bedroom 2 heater",
      "Radiador del dormitorio 2"
    ),
    BEDROOM2,
    { mode: "eco", modes: ["comfort", "eco", "frost", "off"] },
    { role: "consumption" }
  ),
  device(
    131,
    "ventilation.unit",
    ["ventilation.unit"],
    "renson",
    w("VMC", "Ventilation", "Ventilación"),
    null,
    {
      flow: 118,
      power: 17,
      air_quality_index: 38,
      main_pollutant: "humidity",
      worst_room: roomName(BATHROOM),
      boost: false,
      sensors: true,
    }
  ),
  device(
    132,
    "ventilation.room",
    ["ventilation.room"],
    "renson",
    roomName(BATHROOM),
    BATHROOM,
    {
      flow: 52,
      nominal: 75,
      level: 70,
      profile: "health",
      boost: false,
      humidity: 68,
      temperature: 21.4,
      air_quality_index: 38,
      main_pollutant: "humidity",
    }
  ),
  device(
    133,
    "ventilation.room",
    ["ventilation.room"],
    "renson",
    roomName(KITCHEN),
    KITCHEN,
    {
      flow: 41,
      nominal: 75,
      level: 55,
      profile: "health",
      boost: false,
      humidity: 51,
      temperature: 20.8,
      co2: 720,
      voc: 180,
      air_quality_index: 22,
    }
  ),
  device(
    134,
    "ventilation.room",
    ["ventilation.room"],
    "renson",
    roomName(BEDROOM),
    BEDROOM,
    {
      flow: 25,
      nominal: 50,
      level: 50,
      profile: "eco",
      boost: false,
      humidity: 47,
      temperature: 18.6,
      co2: 610,
      air_quality_index: 18,
    }
  ),
  device(
    151,
    "remote",
    ["button"],
    "hue",
    w("Télécommande", "Remote", "Mando"),
    LIVING,
    { buttons: 4 }
  ),
  device(
    161,
    "tv",
    ["media.tv"],
    "androidtv",
    w("Télé du salon", "Living room TV", "Tele del salón"),
    LIVING,
    {
      on: true,
      volume: 22,
      muted: false,
      app: "Arte",
      apps: TV_APPS,
      input: "HDMI 1",
      inputs: ["HDMI 1", "HDMI 2"],
      playing: true,
      title: w("Au fil de l'eau", "Along the river", "Río abajo"),
      model: "Google TV",
    }
  ),
  device(
    162,
    "speaker",
    ["media.player"],
    "sonos",
    SPEAKERS.living,
    LIVING,
    speaker(player(true, 24, 2))
  ),
  device(
    163,
    "speaker",
    ["media.player"],
    "sonos",
    SPEAKERS.kitchen,
    KITCHEN,
    speaker(player(false, 18, 1))
  ),
  device(
    164,
    "vacuum",
    ["vacuum"],
    "roborock",
    w("Aspirateur", "Vacuum", "Aspirador"),
    LIVING,
    {
      status: "docked",
      battery: 100,
      fan_speed: "balanced",
      fan_speeds: ["quiet", "balanced", "turbo", "max"],
      area: 48,
      duration: 52,
    }
  ),
  device(
    165,
    "lock",
    ["lock"],
    "nuki",
    w("Porte d'entrée", "Front door", "Puerta de entrada"),
    HALL,
    { locked: true, status: "locked", openable: true, battery: 82 }
  ),
  device(
    166,
    "doorbell",
    ["camera", "button"],
    "reolink",
    w("Sonnette", "Doorbell", "Timbre"),
    HALL,
    { online: true, motion: false, last_event: "person", buttons: 1 }
  ),
  device(
    167,
    "camera",
    ["camera"],
    "reolink",
    w("Caméra du jardin", "Garden camera", "Cámara del jardín"),
    GARDEN,
    { online: true, motion: false, last_event: "animal" }
  ),
  device(
    174,
    "sensor",
    ["sensor.contact"],
    "zigbee2mqtt",
    w("Fenêtre de la cuisine", "Kitchen window", "Ventana de la cocina"),
    KITCHEN,
    { open: false, battery: 91 }
  ),
  device(
    175,
    "sensor",
    ["sensor.motion"],
    "zigbee2mqtt",
    w("Mouvement de l'entrée", "Hall motion", "Movimiento de la entrada"),
    HALL,
    { motion: false, battery: 76 }
  ),
  device(
    176,
    "sensor",
    ["sensor.leak"],
    "zigbee2mqtt",
    w("Fuite sous l'évier", "Leak under the sink", "Fuga bajo el fregadero"),
    KITCHEN,
    { leak: false, battery: 88 }
  ),
  device(
    177,
    "sensor",
    ["sensor.smoke"],
    "zigbee2mqtt",
    w("Détecteur de fumée", "Smoke alarm", "Detector de humo"),
    HALL,
    { smoke: false, battery: 95 }
  ),
  device(
    178,
    "sensor",
    ["environment.sensor"],
    "zigbee2mqtt",
    w("Capteur de la chambre 2", "Bedroom 2 sensor", "Sensor del dormitorio 2"),
    BEDROOM2,
    { temperature: 17.1, humidity: 52, battery: 84 }
  ),
  device(
    179,
    "sensor",
    ["environment.sensor"],
    "zigbee2mqtt",
    w("Air du bureau", "Office air", "Aire del despacho"),
    OFFICE,
    { temperature: 19.2, humidity: 46, co2: 780 }
  ),
  device(
    180,
    "sensor",
    ["environment.sensor"],
    "zigbee2mqtt",
    w("Capteur de la salle de bains", "Bathroom sensor", "Sensor del baño"),
    BATHROOM,
    { temperature: 21.4, humidity: 68, battery: 90 }
  ),
  device(
    185,
    "calendar.agenda",
    ["calendar.agenda"],
    "waste",
    w("Poubelles", "Bins", "Basura"),
    null,
    {}
  ),
  device(
    201,
    "audio.deck",
    ["audio.deck"],
    "ambiance",
    w("Platine A", "Deck A", "Plato A"),
    null,
    deck(player(true, 60, 2), LIVING),
    { reference: "deck_a" }
  ),
  device(
    202,
    "audio.deck",
    ["audio.deck"],
    "ambiance",
    w("Platine B", "Deck B", "Plato B"),
    null,
    deck(
      {
        playing: false,
        volume: 60,
        favorites: FAVORITES,
        favorite_arts: [cover(150), cover(45), cover(280)],
      },
      null
    ),
    { reference: "deck_b" }
  ),
  device(
    203,
    "audio.mixer",
    ["audio.mixer"],
    "ambiance",
    w("Table", "Mixer", "Mesa"),
    null,
    {
      crossfader: 0,
      master: 100,
      fade_s: 8,
      scenarios: [],
      scenario_book: "[]",
    },
    { reference: "table" }
  ),
  device(
    204,
    "button",
    ["button"],
    "ambiance",
    "Pads A",
    null,
    pads([
      w("Dîner", "Dinner", "Cena"),
      w("Film", "Movie", "Película"),
      w("Fête", "Party", "Fiesta"),
    ]),
    { reference: "pads_a" }
  ),
  device(205, "button", ["button"], "ambiance", "Pads B", null, pads([]), {
    reference: "pads_b",
  }),
]

export const find = (id: number) => devices.find((d) => d.id === id)
export const named = (id: number) => {
  const d = find(id)
  return { name: d?.name ?? "", room_id: d?.room_id ?? null }
}

const stateOf = (d: DeviceView) => d.state as State
const put = (d: DeviceView, state: State) => {
  d.state = { ...d.state, ...state }
}

// ---------- What moves by itself ----------

const COVER_S = 12
type Motion = { from: number; to: number; since: number }
const covers = new Map<number, Motion>()

function moveCover(d: DeviceView, t: number) {
  const m = covers.get(d.id)
  if (!m) return
  const done = Math.min(
    1,
    (t - m.since) / Math.max(1, (COVER_S * Math.abs(m.to - m.from)) / 100)
  )
  put(d, {
    position: Math.round(m.from + (m.to - m.from) * done),
    target: m.to,
    moving: done === 1 ? "stopped" : m.to > m.from ? "opening" : "closing",
  })
  if (done === 1) covers.delete(d.id)
}

let playedAt = now()
function play(d: DeviceView, elapsed: number) {
  const s = stateOf(d)
  if (s.playing !== true || typeof s.track !== "number") return
  let at = (s.track_position as number) + elapsed
  let track = s.track
  while (at >= PLAYLIST[track - 1].secs) {
    at -= PLAYLIST[track - 1].secs
    track = (track % PLAYLIST.length) + 1
  }
  put(d, { ...song(track), track_position: at })
}

/** The next collection: Tuesday, at 6. */
function collection() {
  let day = midnight()
  while (new Date(day * 1000).getDay() !== 2 || day + 6 * 3600 < now())
    day = midnight(day, 1)
  const at = day + 6 * 3600
  return {
    busy: false,
    next_title: w("Bac jaune", "Recycling bin", "Contenedor amarillo"),
    next_at: new Date(at * 1000).toISOString(),
    next_in: Math.round((at - now()) / 60),
  }
}

/** The measures of now, written into the devices. */
export function refresh() {
  const t = now()
  const flow = flowsNow()
  const elapsed = t - playedAt
  playedAt = t
  for (const d of devices) {
    if (d.source === "airzone") {
      const ref = d.reference as { system_id: number; zone_id: number }
      const z = zoneAt(ref.system_id, ref.zone_id)
      if (z)
        d.state = {
          on: z.on,
          room_temp: z.room_temp,
          humidity: z.humidity,
          setpoint: z.setpoint,
          mode: z.mode,
          speed: z.speed,
          sleep: z.sleep,
          demand: z.demand,
          air_quality: z.air_quality?.level ?? null,
        }
      continue
    }
    if (covers.has(d.id)) moveCover(d, t)
    if (d.traits.some((x) => x === "media.player@1" || x === "audio.deck@1"))
      play(d, elapsed)
    if (d.kind === "solar.panel") {
      const part = panelShare(d.id)
      put(d, {
        power: r1(flow.solar * part),
        voltage: 38.2,
        current: r1((flow.solar * part) / 38.2),
        energy_today: r1(energyToday(ID.inverter) * part),
        energy_total: r1(6123.4 * part),
        inverter: INVERTER,
        port: d.id - 190,
      })
    }
    if (d.traits.includes("camera@1"))
      put(d, {
        image_at: t - (t % 600),
        last_event_at: t - (t % 600) - (d.id === 166 ? 5400 : 0),
      })
    switch (d.id) {
      case ID.grid:
        put(d, {
          power: flow.grid,
          energy_in: 8341.2,
          energy_out: 1922.6,
          voltage: 231,
        })
        break
      case ID.inverter:
        put(d, {
          power: flow.solar,
          energy_today: r1(energyToday(ID.inverter)),
          energy_total: 6123.4,
          temperature: 38.5,
          panels: PANELS,
        })
        break
      case ID.battery:
        put(d, {
          power: flow.battery,
          soc: flow.soc,
          capacity: 10,
          status:
            flow.battery > 20
              ? "charging"
              : flow.battery < -20
                ? "discharging"
                : "idle",
        })
        break
      case ID.charger: {
        const watts = power(ID.charger)
        put(d, {
          status: watts > 0 ? "charging" : "plugged",
          vehicle: true,
          power: watts,
          session_energy: r1(energyToday(ID.charger)),
          session_secs: watts > 0 ? 5400 : 0,
        })
        break
      }
      case ID.waterHeater:
        put(d, { power: power(d.id), on: power(d.id) > 0 })
        break
      case ID.washer:
      case ID.tvPlug:
      case ID.fridge:
      case ID.bathHeater:
      case ID.bedroomHeater:
        put(d, { power: power(d.id) })
        break
      case 129:
        d.state = forecastState()
        break
      case 185:
        d.state = collection()
        break
    }
  }
}

function forecastState(): State {
  const sum = (from: number, to: number) => {
    let wh = 0
    for (let ts = from; ts < to; ts += 900) wh += solar(ts) / 4
    return r1(wh / 1000)
  }
  const start = midnight()
  const next = midnight(start, 1)
  return {
    power: solar(now()),
    energy_today: sum(start, next),
    energy_remaining: sum(now(), next),
    energy_tomorrow: r1(sum(next, midnight(start, 2)) * 0.85),
  }
}

export function forecast() {
  const power: [number, number][] = []
  for (let ts = midnight(); ts < midnight(now(), 2); ts += 3600)
    power.push([ts, solar(ts)])
  return { series: { power } }
}

// ---------- The commands ----------

const HEATER_POWER: Record<string, number> = { comfort: 750, eco: 200 }

/** Applies an action to a device, as its driver would. */
export function act(
  d: DeviceView,
  trait: string,
  action: string,
  params: State
): DeviceView {
  const s = stateOf(d)
  switch (`${trait}.${action}`) {
    case "climate.zone.set": {
      const ref = d.reference as { system_id: number; zone_id: number }
      const z = zoneAt(ref.system_id, ref.zone_id)
      if (z) command(z, params)
      break
    }
    case "light.set": {
      const set = { ...params }
      delete set.transition_ms
      put(d, {
        ...set,
        on: set.on ?? true,
        ...(set.color ? { mode: "color" } : {}),
        ...(set.color_temp ? { mode: "white" } : {}),
      })
      break
    }
    case "switch.relay.set": {
      put(d, { on: params.on })
      const usual: Record<number, number> = {
        [ID.waterHeater]: 1800,
        [ID.washer]: 420,
        [ID.tvPlug]: 95,
        [ID.fridge]: 85,
      }
      if (usual[d.id]) choosePower(d.id, params.on ? usual[d.id] : 0)
      break
    }
    case "climate.heater.set":
      put(d, { mode: params.mode })
      choosePower(d.id, HEATER_POWER[String(params.mode)] ?? 0)
      break
    case "cover.position.set":
      covers.set(d.id, {
        from: s.position as number,
        to: params.position as number,
        since: now(),
      })
      put(d, { target: params.position })
      moveCover(d, now())
      break
    case "cover.position.stop":
      covers.delete(d.id)
      put(d, { target: s.position, moving: "stopped" })
      break
    case "ev.charger.start":
    case "ev.charger.set_limit": {
      const amps = (params.limit as number | undefined) ?? (s.limit as number)
      const starts = action === "start"
      put(d, { limit: amps, ...(starts ? { paused: false } : {}) })
      if (starts || s.status === "charging") choosePower(d.id, amps * 230)
      break
    }
    case "ev.charger.stop":
      put(d, { paused: true })
      choosePower(d.id, 0)
      break
    case "ev.charger.lock":
      put(d, { locked: params.locked })
      break
    case "ev.charger.set_auto_limit":
      put(d, { auto_limit: params.on })
      break
    case "lock.set":
      put(d, {
        locked: params.locked,
        status: params.locked ? "locked" : "unlocked",
      })
      break
    case "lock.open":
      put(d, { locked: false, status: "open" })
      break
    case "vacuum.start":
      put(d, { status: "cleaning", area: 0, duration: 0 })
      break
    case "vacuum.pause":
      put(d, { status: "paused" })
      break
    case "vacuum.stop":
      put(d, { status: "idle" })
      break
    case "vacuum.dock":
      put(d, { status: "docked" })
      break
    case "button.press":
      put(d, {
        last_button: params.button,
        last_press: params.press ?? "single",
        last_at: now(),
      })
      break
    case "ventilation.room.boost":
    case "ventilation.unit.boost":
      put(d, {
        boost: true,
        boost_remaining: ((params.minutes as number) ?? 30) * 60,
      })
      break
    case "ventilation.room.stop_boost":
    case "ventilation.unit.stop_boost":
      put(d, { boost: false, boost_remaining: null })
      break
    case "ventilation.room.set_profile":
      put(d, { profile: params.profile })
      break
    case "media.tv.select_input":
      put(d, { on: true, input: params.input, app: null, title: null })
      break
    case "media.tv.launch_app":
      put(d, { on: true, app: params.app, title: null, playing: false })
      break
    case "media.player.next":
    case "media.player.previous":
    case "audio.deck.next":
    case "audio.deck.previous": {
      const n = PLAYLIST.length
      const step = action === "next" ? 0 : n - 2
      put(d, song(((((s.track as number) ?? n) + step) % n) + 1))
      break
    }
    case "media.player.play_track":
    case "audio.deck.play_track":
      put(d, { ...song(params.track as number), playing: true })
      break
    case "media.player.play_favorite":
    case "audio.deck.play_favorite":
      put(d, {
        ...player(
          true,
          s.volume as number,
          (FAVORITES.indexOf(String(params.favorite)) % PLAYLIST.length) + 1
        ),
        favorite: params.favorite,
      })
      break
    case "media.player.seek":
    case "audio.deck.seek":
      put(d, { track_position: params.position })
      break
    case "media.player.tone":
    case "media.player.play_mode":
    case "audio.deck.tone":
    case "audio.deck.play_mode":
      put(d, params)
      break
    case "audio.deck.clear_queue":
      put(d, { queue: [], track: null, title: null, playing: false })
      break
    case "audio.deck.set_lights":
      put(d, {
        ...(params.sync !== undefined ? { sync: params.sync } : {}),
        ...(params.color ? { light_color: params.color } : {}),
        ...(params.brightness !== undefined
          ? { light_brightness: params.brightness }
          : {}),
        ...(params.effect ? { light_effect: params.effect } : {}),
        ...(params.speed ? { light_speed: params.speed } : {}),
      })
      break
    case "audio.deck.toggle_light":
      put(d, { deck_lights: toggled(s.deck_lights, params.light) })
      break
    case "audio.deck.toggle_room":
      put(d, { rooms: toggled(s.rooms, String(params.room)) })
      break
    case "audio.deck.toggle_speaker":
      put(d, { zone_speakers: toggled(s.zone_speakers, params.speaker) })
      break
    case "audio.mixer.fade":
      put(d, { crossfader: params.crossfader })
      break
    default:
      // What sets fields of the state by their name (a fan, a TV, a speaker, a mixer).
      if (action === "set") put(d, params)
  }
  refresh()
  return d
}

const toggled = (list: unknown, value: unknown) => {
  const all = Array.isArray(list) ? (list as unknown[]) : []
  return all.includes(value) ? all.filter((x) => x !== value) : [...all, value]
}

export function update(d: DeviceView, input: DeviceInput): DeviceView {
  const {
    measures_device_id,
    measures_room_id,
    energy_label,
    name,
    apart,
    ...same
  } = input
  Object.assign(d, same)
  if (name) d.name = name
  if (typeof apart === "boolean") d.apart = apart
  if (measures_device_id !== undefined)
    d.measures.device_id = measures_device_id
  if (measures_room_id !== undefined) d.measures.room_id = measures_room_id
  if (energy_label !== undefined) d.measures.label = energy_label || null
  const ref = d.reference as { system_id?: number; zone_id?: number }
  if (name && d.source === "airzone") {
    const z = zoneAt(ref.system_id!, ref.zone_id!)
    if (z) z.name = name
  }
  return d
}

// ---------- The history ----------

type Measure = (ts: number) => number
const wave =
  (mean: number, swing: number, phase = 0): Measure =>
  (ts) =>
    mean + swing * Math.sin(((hourOf(ts) - 9 + phase) / 24) * 2 * Math.PI)

/** The fields of a device that have a history, and their value at a time. */
export function measuresOf(d: DeviceView): Record<string, Measure> {
  const s = stateOf(d)
  const num = (k: string) =>
    typeof s[k] === "number" ? (s[k] as number) : null
  switch (d.id) {
    case ID.grid:
      return { power: (ts) => flowsAt(ts).grid }
    case ID.inverter:
      return { power: solar }
    case ID.battery:
      return {
        soc: (ts) => flowsAt(ts).soc,
        power: (ts) => flowsAt(ts).battery,
      }
    case 129:
      return { power: solar }
  }
  if (d.kind === "solar.panel")
    return { power: (ts) => solar(ts) * panelShare(d.id) }
  if (d.source === "airzone")
    return {
      room_temp: wave((num("room_temp") ?? 19) - 0.2, 0.7),
      humidity: wave(num("humidity") ?? 45, 3, d.id),
      setpoint: (ts) =>
        (num("setpoint") ?? 19) - (hourOf(ts) < 6 || hourOf(ts) > 22 ? 1.5 : 0),
    }
  const out: Record<string, Measure> = {}
  if (d.traits.includes("energy.power@1")) out.power = (ts) => power(d.id, ts)
  if (d.traits.includes("ventilation.room@1")) {
    out.humidity = (ts) =>
      wave((num("humidity") ?? 50) - 6, 3)(ts) +
      8 * Math.max(0, Math.sin(((hourOf(ts) - 6) / 3) * Math.PI))
    out.flow = (ts) => (num("flow") ?? 40) * (0.8 + 0.2 * Math.sin(ts / 7000))
    if (num("co2") !== null) out.co2 = wave(num("co2")!, 120, d.id)
  }
  if (d.traits.includes("ventilation.unit@1"))
    out.flow = (ts) => 110 + 25 * Math.sin(ts / 6000)
  if (d.traits.includes("environment.sensor@1"))
    for (const [k, swing] of [
      ["temperature", 0.8],
      ["humidity", 4],
      ["co2", 180],
    ] as const)
      if (num(k) !== null) out[k] = wave(num(k)!, swing, d.id)
  return out
}

export function history(
  d: DeviceView,
  from: number,
  until: number,
  bucket: number
) {
  const step = Math.max(300, bucket)
  const end = Math.min(until, now())
  const series: Record<string, [number, number][]> = {}
  for (const [field, f] of Object.entries(measuresOf(d))) {
    series[field] = []
    for (let ts = Math.ceil(from / step) * step; ts <= end; ts += step)
      series[field].push([ts, Math.round(f(ts) * 10) / 10])
  }
  const mode = d.state?.mode
  return {
    bucket: step,
    series,
    oldest: midnight(end, -400),
    ...(d.kind === "climate.heater"
      ? { modes: heaterModes(from, end, String(mode)) }
      : {}),
  }
}

function heaterModes(from: number, end: number, mode: string) {
  const modes: { since: number; until: number; mode: string }[] = []
  for (let day = midnight(from); day < end; day = midnight(day, 1))
    for (const [a, b, m] of [
      [0, 6, "eco"],
      [6, 8, "comfort"],
      [8, 19, "eco"],
      [19, 22, "comfort"],
      [22, 24, "eco"],
    ] as const) {
      const since = Math.max(from, day + a * 3600)
      const until = Math.min(end, day + b * 3600)
      if (until > since) modes.push({ since, until, mode: m })
    }
  const last = modes.at(-1)
  if (last && last.mode !== mode)
    modes.splice(
      -1,
      1,
      { ...last, until: Math.max(last.since, end - 60) },
      {
        since: Math.max(last.since, end - 60),
        until: end,
        mode,
      }
    )
  return modes
}

export function zoneHistory(z: Zone, hours: number) {
  const end = now()
  const step = hours <= 24 ? 300 : hours <= 168 ? 1800 : 7200
  return Array.from({ length: Math.floor((hours * 3600) / step) }, (_, i) => {
    const ts = end - hours * 3600 + i * step
    const h = hourOf(ts)
    const on = (h >= 6 && h < 9) || (h >= 17 && h < 23)
    const room =
      (z.setpoint ?? 19) -
      (on ? 0.3 : 1.4) +
      Math.sin(((h + z.zone_id) / 24) * 2 * Math.PI) * 0.6
    return {
      ts,
      room_temp: r1(room),
      humidity: Math.round(wave(z.humidity ?? 45, 4, z.zone_id)(ts)),
      setpoint: on ? z.setpoint : null,
      is_on: on,
      mode: 3,
      demand_secs: on && room < (z.setpoint ?? 19) - 0.2 ? step : 0,
      air_quality: z.air_quality
        ? h >= 19 && h < 20
          ? 3
          : h >= 17 && h < 22
            ? 2
            : 1
        : null,
    }
  })
}

export function daily(z: Zone, days: number) {
  const step = 1800
  return Array.from({ length: days }, (_, i) => {
    const start = midnight(now(), i + 1 - days)
    const all = zoneHistory(z, 24)
    const on = all.filter((r) => r.is_on)
    const temps = all.map((r) => r.room_temp + ((i * 7) % 5) / 10 - 0.2)
    const good = on.filter(
      (r) => Math.abs(r.room_temp - (r.setpoint ?? 0)) <= 0.8
    ).length
    const part = 1 - ((i * 3) % 4) / 20
    const share = (n: number) => Math.round((n / all.length) * 86_400)
    return {
      day: dayName(start),
      min_temp: r1(Math.min(...temps)),
      max_temp: r1(Math.max(...temps)),
      avg_temp: r1(temps.reduce((a, b) => a + b, 0) / temps.length),
      avg_humidity: z.humidity,
      recorded_secs: all.length * step,
      on_secs: share(on.length),
      comfort_secs: Math.round(share(good) * part),
      comfort: on.length ? (good / on.length) * part : null,
      demand_secs: Math.round(share(on.length) * 0.4 * part),
      air_quality_secs: z.air_quality
        ? { good: 68_400, regular: 14_400, bad: 3_600 }
        : null,
    }
  })
}
