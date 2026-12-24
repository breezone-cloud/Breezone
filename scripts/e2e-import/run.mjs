#!/usr/bin/env node
// Moving in from another box, end to end: a real Home Assistant (container) with a real MQTT broker, a
// real ESPHome node and a fake Shelly is filled as its user would, backed up, then imported in an empty
// Breezone, which must find the same home and drive the same devices.
//
//   node scripts/e2e-import/run.mjs          # two minutes or so (more the first time: images, ESPHome)
//   node scripts/e2e-import/run.mjs --keep   # leaves everything running at the end, to look at it
//
// Needs Docker, Node 22+ and Rust. Everything is made up and removed at the end; only the compiled
// ESPHome node stays in data/e2e-import/. Breezone and Home Assistant look at nothing of the real network.
//   E2E_HOST       this machine's address, as the containers and Breezone both reach it (guessed)
//   E2E_HA_IMAGE   another version of Home Assistant
import assert from "node:assert/strict"
import { execFile, spawn } from "node:child_process"
import { randomBytes } from "node:crypto"
import { createSocket } from "node:dgram"
import { copyFileSync, createWriteStream, existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import { createServer as createTcp } from "node:net"
import { dirname, join, resolve } from "node:path"
import { fileURLToPath } from "node:url"
import { promisify } from "node:util"
import { HomeAssistant } from "./homeassistant.mjs"
import { startShelly } from "./shelly.mjs"

const HERE = dirname(fileURLToPath(import.meta.url))
const ROOT = resolve(HERE, "../..")
const HOME_ASSISTANT = process.env.E2E_HA_IMAGE || "ghcr.io/home-assistant/home-assistant:2026.12.3"
const MOSQUITTO = "eclipse-mosquitto:2"
const ESPHOME = "ghcr.io/esphome/esphome:2026.12.2"
/** The modules the home needs, built from this repository. */
const MODULES = ["shelly", "mqtt", "esphome", "agenda"]

const keep = process.argv.includes("--keep")
const run = promisify(execFile)
const wait = (ms) => new Promise((r) => setTimeout(r, ms))
const cache = join(ROOT, "data/e2e-import/esphome")
const work = join(ROOT, `data/e2e-import/run-${process.pid}`)
const named = (what) => `breezone-e2e-${process.pid}-${what}`

const started = Date.now()
const say = (text) => console.log(`[${String(Math.round((Date.now() - started) / 1000)).padStart(3)} s] ${text}`)
const ok = (text) => console.log(`        ✓ ${text}`)

const cleanups = []
const docker = (...args) => run("docker", args, { maxBuffer: 64 << 20 }).then((r) => r.stdout.trim())
async function container(what, ...args) {
  const name = named(what)
  cleanups.push(() => docker("rm", "-f", "-v", name))
  await docker("run", "-d", "--name", name, ...args)
  return name
}

async function until(what, test, seconds = 60) {
  const end = Date.now() + seconds * 1000
  let last
  while (Date.now() < end) {
    try {
      const v = await test()
      if (v) return v
    } catch (e) {
      last = e
    }
    await wait(300)
  }
  throw new Error(`${what}: not after ${seconds} s${last ? ` (${last.message})` : ""}`)
}

const freePort = () =>
  new Promise((done, failed) => {
    const s = createTcp().once("error", failed)
    s.listen(0, "0.0.0.0", () => {
      const { port } = s.address()
      s.close(() => done(port))
    })
  })

/** The address of this machine on its network (nothing is sent). */
const ownAddress = () =>
  new Promise((done, failed) => {
    const s = createSocket("udp4").once("error", failed)
    s.connect(9, "192.0.2.1", () => {
      done(s.address().address)
      s.close()
    })
  })

// ---- The pieces ---------------------------------------------------------------------------

async function buildEsphome() {
  mkdirSync(cache, { recursive: true })
  const secrets = join(cache, "secrets.yaml")
  if (!existsSync(secrets)) writeFileSync(secrets, `api_key: "${randomBytes(32).toString("base64")}"\n`)
  const [source, copy] = [join(HERE, "station.yaml"), join(cache, "station.yaml")]
  const program = join(cache, ".esphome/build/station/.pioenvs/station/program")
  const stamp = join(cache, "built-with")
  const wanted = `${ESPHOME}\n${readFileSync(secrets, "utf8")}${readFileSync(source, "utf8")}`
  if (!existsSync(program) || !existsSync(stamp) || readFileSync(stamp, "utf8") !== wanted) {
    copyFileSync(source, copy)
    await docker("run", "--rm", "--name", named("compile"), "-v", `${cache}:/config`, ESPHOME, "compile", "station.yaml")
    writeFileSync(stamp, wanted)
  }
  return readFileSync(secrets, "utf8").match(/"(.+)"/)[1]
}

/** Breezone and its modules, built from this repository. */
async function buildBreezone() {
  const cargo = (dir, ...args) => run("cargo", args, { cwd: join(ROOT, dir), maxBuffer: 64 << 20 })
  await Promise.all([
    cargo("modules", "build", "-q", "--release", "--target", "wasm32-wasip2", ...MODULES.flatMap((m) => ["-p", `breezone-module-${m}`])),
    cargo("server", "build", "-q", "--bin", "breezone-server", "--bin", "module-publish"),
  ])
  mkdirSync(join(work, "modules"), { recursive: true })
  for (const m of MODULES) {
    const wasm = join(ROOT, `modules/target/wasm32-wasip2/release/breezone_module_${m}.wasm`)
    await run(join(ROOT, "server/target/debug/module-publish"), ["pack", join(ROOT, `modules/${m}/manifest.json`), wasm, join(work, "modules")])
  }
}

class Breezone {
  constructor(port) {
    this.base = `http://127.0.0.1:${port}`
  }

  static async start() {
    const port = await freePort()
    for (const d of ["data", "web", "radio/zigbee", "radio/zwave", "radio/thread"]) mkdirSync(join(work, d), { recursive: true })
    const log = createWriteStream(join(work, "breezone.log"))
    // Its own environment only: nothing of the one of this machine's owner.
    const server = spawn(join(ROOT, "server/target/debug/breezone-server"), [], {
      cwd: work,
      env: {
        PATH: process.env.PATH,
        HOME: process.env.HOME,
        TZ: "Europe/Paris",
        BREEZONE_BIND: "127.0.0.1",
        BREEZONE_PORT: String(port),
        BREEZONE_DATA_DIR: join(work, "data"),
        BREEZONE_WEB_DIR: join(work, "web"),
        BREEZONE_MODULES_DEV: join(work, "modules"),
        BREEZONE_MODULES_LOOPBACK: "1",
        BREEZONE_SCAN_SUBNET: "127.0.0.0/30",
        BREEZONE_AIRZONE_CLOUD_URL: "http://127.0.0.1:9",
        BREEZONE_ZIGBEE_SETUP: join(work, "radio/zigbee"),
        BREEZONE_ZWAVE_SETUP: join(work, "radio/zwave"),
        BREEZONE_THREAD_SETUP: join(work, "radio/thread"),
      },
      stdio: ["ignore", "pipe", "pipe"],
    })
    server.stdout.pipe(log)
    server.stderr.pipe(log)
    cleanups.push(() => server.kill())
    const b = new Breezone(port)
    await until("Breezone starts", async () => {
      if (server.exitCode !== null) throw new Error("it stopped, see breezone.log")
      return (await fetch(`${b.base}/health`)).ok
    })
    const { access_token } = await b.call("POST", "/api/setup", { username: "admin", password: "motdepasse1" })
    b.token = access_token
    return b
  }

  async send(method, path, body, headers = {}) {
    const raw = Buffer.isBuffer(body)
    const r = await fetch(this.base + path, {
      method,
      headers: { ...(!raw && { "Content-Type": "application/json" }), ...(this.token && { Authorization: `Bearer ${this.token}` }), ...headers },
      body: raw || body === undefined ? body : JSON.stringify(body),
    })
    const text = await r.text()
    let json = null
    try {
      json = JSON.parse(text)
    } catch {
      /* not JSON */
    }
    return { status: r.status, text, json }
  }

  async call(method, path, body) {
    const r = await this.send(method, path, body)
    if (r.status >= 300) throw new Error(`Breezone, ${method} ${path}: HTTP ${r.status} ${r.text}`)
    return r.json
  }

  analyze(file, key) {
    return this.send("POST", "/api/import/analyze?source=homeassistant", file, key ? { "Breezone-Backup-Key": key } : {})
  }

  /** Imports what was read, all of what can be taken, and waits for the end. */
  async import(report) {
    const integrations = report.integrations.filter((i) => ["ready", "install"].includes(i.status) && MODULES.includes(i.module)).map((i) => i.id)
    const rooms = report.rooms.map((r) => ({ id: r.id, name: r.name }))
    const scenes = report.scenes.filter((s) => s.actions > 0).map((s) => s.id)
    const automations = report.automations.filter((a) => !a.reason).map((a) => a.id)
    await this.call("POST", `/api/import/${report.id}/run`, { rooms, integrations, scenes, automations })
    return until("the import ends", async () => {
      const last = await this.call("GET", "/api/import/last")
      // One waits for a sensor of the radio network, which is not moved.
      return !last.running && last.silent.length === 0 && last.pending.length <= 1 && last
    }, 90)
  }
}

// ---- The test -----------------------------------------------------------------------------

async function main() {
  await docker("version")
  rmSync(work, { recursive: true, force: true })
  mkdirSync(work, { recursive: true })
  const host = process.env.E2E_HOST || (await ownAddress())

  say("Builds: Breezone, its modules, the ESPHome node; Home Assistant starts")
  const [mqttPort, espPort, haPort] = [await freePort(), await freePort(), await freePort()]
  const mqttPassword = randomBytes(12).toString("hex")
  const ics = randomBytes(12).toString("hex")

  const shelly = await startShelly("0200000000C1")
  cleanups.push(() => shelly.close())
  const calendar = createServer((req, res) => {
    const day = (n) => new Date(Date.now() + n * 86400e3).toISOString().slice(0, 10).replaceAll("-", "")
    if (!req.url.includes(ics)) return res.writeHead(404).end()
    res.writeHead(200, { "Content-Type": "text/calendar; charset=utf-8" })
    res.end(
      ["BEGIN:VCALENDAR", "VERSION:2.0", "PRODID:-//e2e//FR", "BEGIN:VEVENT", "UID:e2e-1", `DTSTAMP:${day(0)}T080000Z`, `DTSTART;VALUE=DATE:${day(2)}`, `DTEND;VALUE=DATE:${day(3)}`, "SUMMARY:Télétravail", "END:VEVENT", "END:VCALENDAR", ""].join("\r\n")
    )
  })
  await new Promise((r) => calendar.listen(0, "0.0.0.0", r))
  cleanups.push(() => (calendar.closeAllConnections(), calendar.close()))

  // The broker, and a plug on it that obeys; next to it a sensor of a Zigbee2MQTT.
  const plug = { identifiers: ["0x02000000a1"], name: "Prise 1", manufacturer: "Essai", model: "MQTT" }
  const sensor = { identifiers: ["zigbee2mqtt_0x00158d0000000b01"], name: "Porte", manufacturer: "Essai", model: "Contact" }
  const found = [
    ["homeassistant/switch/e2e_plug/config", { name: null, unique_id: "e2e_plug", object_id: "e2e_plug", state_topic: "e2e/plug/state", command_topic: "e2e/plug/set", device: plug }],
    ["homeassistant/binary_sensor/0x00158d0000000b01/contact/config", { name: "Contact", unique_id: "0x00158d0000000b01_contact_zigbee2mqtt", state_topic: "zigbee2mqtt/Porte", value_template: "{{ value_json.contact }}", payload_on: false, payload_off: true, device_class: "door", device: sensor }],
    ["zigbee2mqtt/Porte", { contact: true }],
  ]
  const login = `-u box -P ${mqttPassword}`
  const script = [
    "set -e",
    `mosquitto_passwd -b -c /tmp/passwords box ${mqttPassword} && chmod 0644 /tmp/passwords`,
    `printf 'listener 1883\\npassword_file /tmp/passwords\\n' > /tmp/broker.conf`,
    "mosquitto -c /tmp/broker.conf &",
    `until mosquitto_pub ${login} -r -t e2e/plug/state -m OFF 2>/dev/null; do sleep 0.2; done`,
    ...found.map(([topic, payload]) => `mosquitto_pub ${login} -r -t ${topic} -m '${JSON.stringify(payload)}'`),
    `mosquitto_sub ${login} -t e2e/plug/set | while read -r v; do mosquitto_pub ${login} -r -t e2e/plug/state -m "$v"; done`,
  ].join("\n")

  const [noiseKey, , , , breezone] = await Promise.all([
    buildEsphome(),
    container("broker", "-p", `${mqttPort}:1883`, MOSQUITTO, "sh", "-c", script),
    container("box", "-p", `127.0.0.1:${haPort}:8123`, "-e", "TZ=Europe/Paris", HOME_ASSISTANT),
    null,
    buildBreezone().then(() => Breezone.start()),
  ])
  await container("station", "-p", `${espPort}:6053`, "-v", `${cache}:/config:ro`, "--entrypoint", "/config/.esphome/build/station/.pioenvs/station/program", ESPHOME)
  const base = `http://127.0.0.1:${haPort}`
  await until("Home Assistant starts", async () => (await fetch(`${base}/api/onboarding`)).ok, 180)

  say("The home of the former box")
  const box = new HomeAssistant(base)
  cleanups.push(() => box.close())
  await box.setUp("Maison d'essai")
  // What is changed while it starts is only written three minutes later.
  await until("Home Assistant has started", async () => (await box.ask("get_config")).state === "RUNNING", 120)
  const ground = await box.ask("config/floor_registry/create", { name: "Rez-de-chaussée", level: 0 })
  const garden = await box.ask("config/floor_registry/create", { name: "Dehors", level: -1 })
  const area = (name, floor) => box.ask("config/area_registry/create", { name, ...(floor && { floor_id: floor.floor_id }) })
  const areas = { salon: await area("Salon d'essai", ground), garage: await area("Garage", ground), jardin: await area("Jardin", garden), cave: await area("Cave") }

  await box.add("mqtt", { broker: { broker: host, port: mqttPort, username: "box", password: mqttPassword, other_settings: { set_client_cert: false, set_ca_cert: "off" } } })
  ok("MQTT, on a broker with a password")
  await box.add("esphome", { user: { host, port: espPort }, encryption_key: { noise_psk: noiseKey } })
  ok("ESPHome, encrypted")
  await box.add("shelly", { user: { device: "manual" }, user_manual: { host, port: shelly.port, verify_ssl: false } })
  ok("Shelly")
  await box.add("remote_calendar", { user: { calendar_name: "Famille", url: `http://${host}:${calendar.address().port}/${ics}/famille.ics`, verify_ssl: true } })
  ok("a calendar, by its private address")

  const device = (what, test) => until(what, async () => (await box.devices()).find(test))
  const has = (id) => (d) => d.identifiers.some(([, v]) => String(v).toLowerCase() === id.toLowerCase())
  const theirs = {
    plug: await device("the MQTT plug", has(plug.identifiers[0])),
    sensor: await device("the Zigbee2MQTT sensor", has(sensor.identifiers[0])),
    station: await device("the ESPHome node", (d) => d.name === "Station"),
    shelly: await device("the Shelly", has("0200000000C1")),
  }
  const place = (d, room, name) => box.ask("config/device_registry/update", { device_id: d.id, area_id: room.area_id, ...(name && { name_by_user: name }) })
  await place(theirs.plug, areas.salon, "Lampe à huile")
  await place(theirs.sensor, areas.salon)
  await place(theirs.station, areas.jardin)
  await place(theirs.shelly, areas.garage, "Congélateur")
  const switches = {
    plug: await until("its switch", () => box.switchOf(theirs.plug.id)),
    station: await until("its switch", () => box.switchOf(theirs.station.id)),
    shelly: await until("its switch", () => box.switchOf(theirs.shelly.id)),
  }
  await box.rest("POST", "/api/config/scene/config/1700000000001", { name: "Soirée", entities: { [switches.plug]: { state: "on" } } })
  const automation = (id, alias, triggers, actions, conditions = []) => box.rest("POST", `/api/config/automation/config/${id}`, { alias, triggers, conditions, actions })
  await automation("1700000000002", "Arroser le matin", [{ trigger: "time", at: "07:00:00" }], [{ action: "switch.turn_on", target: { entity_id: switches.station } }], [{ condition: "state", entity_id: switches.shelly, state: "on" }])
  // As the pages of the box make them: by the device, and the id of its entity in the registry.
  const registry = await box.ask("config/entity_registry/list")
  const shellySwitch = registry.find((e) => e.entity_id === switches.shelly)
  await automation("1700000000003", "Quand il s'arrête", [{ trigger: "device", device_id: theirs.shelly.id, domain: "switch", entity_id: shellySwitch.id, type: "turned_off" }], [{ action: "scene.turn_on", target: { entity_id: "scene.soiree" } }])
  await automation("1700000000004", "Avec un modèle", [{ trigger: "template", value_template: "{{ is_state('sun.sun', 'above_horizon') }}" }], [{ action: "switch.turn_off", target: { entity_id: switches.plug } }])
  await automation("1700000000005", "Quand la porte s'ouvre", [{ trigger: "state", entity_id: registry.find((e) => e.device_id === theirs.sensor.id).entity_id, to: "on" }], [{ action: "switch.turn_on", target: { entity_id: switches.plug } }])
  ok("floors, rooms, names, a scene, automations")

  say("Its backups")
  // It writes its registries some ten seconds after a change, and a backup only holds what is written.
  const written = [["core.config", "Maison d'essai"], ["core.config_entries", ics], ["core.floor_registry", "Dehors"], ["core.area_registry", "Cave"], ["core.device_registry", "Congélateur"], ["core.entity_registry", switches.shelly]]
  await until("the registries are written", async () => {
    const files = await Promise.all(written.map(([file]) => docker("exec", named("box"), "cat", `/config/.storage/${file}`)))
    return files.every((text, i) => text.includes(written[i][1]))
  })
  const backupKey = randomBytes(12).toString("hex")
  const encrypted = await box.backup("Chiffrée", backupKey)
  const clear = await box.backup("En clair")
  ok(`encrypted (${Math.round(encrypted.length / 1024)} KB) and in clear`)
  const before = await box.registries()

  say("The report")
  const secrets = { "the password of the broker": mqttPassword, "the key of the ESPHome node": noiseKey, "the private address of the calendar": ics, "the key of the backup": backupKey }
  const noSecret = (text, where) => {
    for (const [what, secret] of Object.entries(secrets)) assert(!text.includes(secret), `${what} is in ${where}`)
  }
  assert.equal((await breezone.analyze(encrypted)).json.reason, "key_needed")
  assert.equal((await breezone.analyze(encrypted, "not-the-key")).json.reason, "wrong_key")
  ok("refused without its key, or with another")
  const reports = []
  for (const [file, key] of [[clear], [encrypted, backupKey]]) {
    const r = await breezone.analyze(file, key)
    assert.equal(r.status, 200, r.text)
    noSecret(r.text, "the report")
    reports.push(r.json)
  }
  const report = reports[1]
  assert.deepEqual(reports.map((r) => r.home.encrypted), [false, true])
  for (const part of ["floors", "rooms", "devices", "integrations", "radios", "scenes", "automations", "left"]) assert.deepEqual(reports[0][part], report[part], part)
  ok("the same, encrypted or not, without any secret")
  assert.equal(report.home.name, "Maison d'essai")
  assert.deepEqual(report.floors.map((f) => f.name), ["Dehors", "Rez-de-chaussée"])
  const roomOf = (name) => report.rooms.find((r) => r.name === name)
  assert.deepEqual(["Salon d'essai", "Garage", "Jardin", "Cave"].map((n) => [roomOf(n)?.floor, roomOf(n)?.devices]), [["Rez-de-chaussée", 2], ["Rez-de-chaussée", 1], ["Dehors", 1], [null, 0]])
  const integration = (domain) => report.integrations.find((i) => i.domain === domain)
  for (const domain of ["mqtt", "esphome", "shelly", "remote_calendar"]) assert.equal(integration(domain)?.status, "ready", `${domain}: ${JSON.stringify(integration(domain))}`)
  assert.equal(report.radios.zigbee2mqtt, 1)
  assert.deepEqual(report.scenes, [{ id: "0", name: "Soirée", entities: 1, actions: 1, reason: null }])
  assert.deepEqual(new Set(report.automations.map((a) => `${a.name}: ${a.reason?.en ?? "taken"}`)), new Set(["Arroser le matin: taken", "Quand il s'arrête: taken", "Avec un modèle: needs a template (Jinja)", "Quand la porte s'ouvre: taken"]))
  ok("floors, rooms, integrations, scenes and automations found")
  assert.deepEqual(report.containers, { zigbee: "missing", zwave: null, matter: null, thread: null })
  ok("the Zigbee container is said to be missing, and only this one")

  say("The import")
  const done = await breezone.import(report)
  noSecret(JSON.stringify(done), "what is kept of the import")
  assert.equal(done.interrupted, false)
  assert.deepEqual(done.integrations, { total: 4, done: 4 })
  const left = Object.fromEntries(done.tasks.map((t) => [t.key, t]))
  assert.deepEqual([left["radio:zigbee2mqtt"].names, left.scenes], [["Porte"], undefined], JSON.stringify(done.tasks))
  assert.deepEqual([done.routines, done.automations, done.pending], [1, 2, ["Quand la porte s'ouvre"]], JSON.stringify(done))
  assert.deepEqual([left.automations.names.toSorted(), left.automations.notes.map((n) => n.name)], [["Arroser le matin", "Quand il s'arrête"], ["Avec un modèle"]])
  const refused = done.tasks.filter((t) => ["refused", "module"].includes(t.kind))
  assert.deepEqual(refused, [], "every integration is taken")
  ok("what is left to do is told, nothing was refused")
  writeFileSync(join(work, "radio/zigbee/ready"), "")
  assert.equal((await breezone.call("GET", "/api/import/last")).containers.zigbee, "waiting")
  ok("the Zigbee container, started since, is seen")

  const home = async () => {
    const [rooms, sources, devices] = await Promise.all(["rooms", "sources", "devices"].map((p) => breezone.call("GET", `/api/${p}`)))
    const room = new Map(rooms.map((r) => [r.id, r.name]))
    const module = new Map(sources.map((s) => [s.id, s.driver]))
    return { rooms, sources, devices: devices.filter((d) => module.has(d.source_id)).map((d) => ({ ...d, module: module.get(d.source_id), room: room.get(d.room_id) ?? null })) }
  }
  const ours = await until("the devices are placed", async () => {
    const h = await home()
    return ["mqtt", "esphome", "shelly"].every((m) => h.devices.some((d) => d.module === m && d.room)) && h
  })
  for (const name of ["Salon d'essai", "Garage", "Jardin", "Cave"]) assert.equal(ours.rooms.filter((r) => r.name === name).length, 1, name)
  const relay = (module, room) => {
    const all = ours.devices.filter((d) => d.module === module && d.room === room && d.traits.some((t) => (t.id ?? t).startsWith("switch.relay")))
    assert.equal(all.length, 1, `${module} in ${room}: ${JSON.stringify(ours.devices.map((d) => [d.module, d.name, d.room, d.traits]))}`)
    return all[0]
  }
  const relays = { plug: relay("mqtt", "Salon d'essai"), shelly: relay("shelly", "Garage"), station: relay("esphome", "Jardin") }
  assert.equal(relays.plug.name, "Lampe à huile")
  assert.equal(relays.shelly.name, "Congélateur")
  ok("each device in its room, with the name its user gave it")

  for (const [what, entity] of Object.entries(switches)) {
    for (const on of [true, false]) {
      await breezone.call("POST", `/api/devices/${relays[what].id}/actions`, { trait: "switch.relay", action: "set", params: { on } })
      // Home Assistant, which still runs, sees the device itself change.
      await until(`${entity} turns ${on ? "on" : "off"}`, async () => (await box.state(entity)) === (on ? "on" : "off"), 20)
    }
  }
  ok("each device obeys Breezone, and the former box sees it")

  const [routines, automations] = await Promise.all(["routines", "automations"].map((p) => breezone.call("GET", `/api/${p}`)))
  assert.deepEqual(routines.map((r) => [r.name, r.actions]), [["Soirée", [{ device_id: relays.plug.id, trait: "switch.relay", action: "set", params: { on: true } }]]])
  const rule = (name) => automations.find((a) => a.name === name)
  assert(automations.length === 2 && automations.every((a) => a.enabled === false), JSON.stringify(automations))
  const watering = rule("Arroser le matin")
  assert.deepEqual([watering.triggers[0].time, watering.conditions[0].device_id, watering.conditions[0].value, watering.actions[0].device_id], ["07:00", relays.shelly.id, true, relays.station.id], JSON.stringify(watering))
  const stops = rule("Quand il s'arrête")
  assert.deepEqual([stops.triggers[0].device_id, stops.triggers[0].value, stops.actions[0].routine_id], [relays.shelly.id, false, routines[0].id], JSON.stringify(stops))
  await breezone.call("POST", `/api/routines/${routines[0].id}/run`)
  await until("the scene turns the plug on", async () => (await box.state(switches.plug)) === "on", 20)
  ok("the scene is a routine that drives the same plug; the automations are there, disabled")

  say("The same import again")
  const again = await breezone.import((await breezone.analyze(clear)).json)
  assert.equal(again.already, 4)
  assert.deepEqual([again.rooms.created, again.routines, again.automations], [0, 0, 0], JSON.stringify(again))
  const twice = await home()
  const summary = (h) => [h.rooms.map((r) => r.name).sort(), h.sources.map((s) => s.name).sort(), h.devices.map((d) => [d.id, d.name, d.room]).sort()]
  assert.deepEqual(summary(twice), summary(ours))
  ok("nothing twice")
  assert.deepEqual(await box.registries(), before)
  ok("the former box is as it was")
  const log = readFileSync(join(work, "breezone.log"), "utf8")
  noSecret(log, "the log of Breezone")
  ok("no secret in the log")

  if (keep) say(`Left running: Breezone ${breezone.base} and Home Assistant ${base} (admin or test / motdepasse1). Ctrl+C removes everything.`)
}

let ending
/** Removes what this run made, and only that. */
function clean(failed) {
  ending ??= (async () => {
    if (failed) {
      for (const what of ["box", "broker", "station"]) {
        const text = await run("docker", ["logs", "--tail", "400", named(what)]).then((r) => r.stdout + r.stderr, () => "")
        if (text) writeFileSync(join(work, `${what}.log`), text)
      }
    }
    for (const end of cleanups.reverse()) await Promise.resolve().then(end).catch(() => {})
    if (failed) console.error(`Logs: ${readdirSync(work).filter((f) => f.endsWith(".log")).map((f) => join(work, f)).join(" ")}`)
    else rmSync(work, { recursive: true, force: true })
  })()
  return ending
}
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => clean(false).then(() => process.exit(130)))

try {
  await main()
  if (keep) await new Promise(() => setInterval(() => {}, 1 << 30))
  await clean(false)
  say("All good")
  process.exit(0)
} catch (e) {
  say(`Failed: ${e.stack}`)
  await clean(true)
  process.exit(1)
}
