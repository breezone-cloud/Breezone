// A Shelly plug (third generation) that a real Home Assistant and Breezone both take for one: its RPC
// over HTTP, and over a WebSocket, which Home Assistant insists on.
import { createHash } from "node:crypto"
import { createServer } from "node:http"

const TEXT = 1
const CLOSE = 8
const PING = 9
const PONG = 10

function frame(opcode, payload) {
  const n = payload.length
  const head =
    n < 126 ? Buffer.from([0x80 | opcode, n]) : Buffer.from([0x80 | opcode, 126, n >> 8, n & 255])
  if (n > 0xffff) throw new Error("too long for this fake")
  return Buffer.concat([head, payload])
}

/** Takes the whole frames out of `buffer`: their contents, and what is left. */
function frames(buffer) {
  const out = []
  for (;;) {
    if (buffer.length < 6) break
    let length = buffer[1] & 127
    let at = 2
    if (length === 126) {
      length = buffer.readUInt16BE(2)
      at = 4
    } else if (length === 127) throw new Error("too long for this fake")
    // Those of a client are always masked.
    if (buffer.length < at + 4 + length) break
    const mask = buffer.subarray(at, at + 4)
    const data = Buffer.from(buffer.subarray(at + 4, at + 4 + length)).map((b, i) => b ^ mask[i % 4])
    out.push({ opcode: buffer[0] & 15, data })
    buffer = buffer.subarray(at + 4 + length)
  }
  return [out, buffer]
}

/** Starts the plug on a free port: `{port, id, on(), close()}`. */
export async function startShelly(mac) {
  const id = `shellyplugsg3-${mac.toLowerCase()}`
  let on = false
  const sockets = new Set()
  const listeners = new Set()

  const relay = () => ({
    id: 0,
    source: "init",
    output: on,
    apower: on ? 1200 : 0,
    voltage: 231.4,
    freq: 50,
    current: on ? 5.2 : 0,
    aenergy: { total: 912.4, by_minute: [0, 0, 0], minute_ts: 1700000000 },
    ret_aenergy: { total: 0, by_minute: [0, 0, 0], minute_ts: 1700000000 },
    temperature: { tC: 31.2, tF: 88.2 },
  })
  const info = {
    name: null,
    id,
    mac,
    slot: 0,
    model: "S3PL-00112EU",
    gen: 3,
    fw_id: "20241121-114210/1.4.4-gb450dfb",
    ver: "1.4.4",
    app: "PlugSG3",
    auth_en: false,
    auth_domain: null,
  }
  const methods = {
    "Shelly.GetDeviceInfo": () => info,
    "Shelly.GetConfig": () => ({
      ble: { enable: false, rpc: { enable: false } },
      cloud: { enable: false, server: null },
      mqtt: { enable: false },
      "switch:0": { id: 0, name: null, initial_state: "restore_last", auto_on: false, auto_off: false },
      sys: { device: { name: null, mac, fw_id: info.fw_id, profile: null }, location: { tz: "Europe/Paris" }, cfg_rev: 1 },
      wifi: { sta: { ssid: "made-up", enable: true } },
      ws: { enable: false, server: null },
    }),
    "Shelly.GetStatus": () => ({
      ble: {},
      cloud: { connected: false },
      mqtt: { connected: false },
      "switch:0": relay(),
      sys: { mac, restart_required: false, time: "12:00", unixtime: 1700000000, uptime: 86400, ram_size: 260000, ram_free: 120000, fs_size: 1048576, fs_free: 524288, cfg_rev: 1, kvs_rev: 0, available_updates: {} },
      wifi: { sta_ip: "192.0.2.30", status: "got ip", ssid: "made-up", rssi: -55 },
      ws: { connected: false },
    }),
    "Shelly.GetComponents": () => ({ components: [], cfg_rev: 1, offset: 0, total: 0 }),
    "Shelly.ListMethods": () => ({ methods: Object.keys(methods) }),
    "Script.List": () => ({ scripts: [] }),
    "Switch.Set": (p) => {
      const was_on = on
      on = p.on === true || p.on === "true"
      const params = { ts: Date.now() / 1000, "switch:0": { id: 0, output: on, apower: relay().apower } }
      for (const tell of listeners) tell({ src: id, method: "NotifyStatus", params })
      return { was_on }
    },
  }

  const server = createServer((req, res) => {
    const url = new URL(req.url, "http://shelly")
    const send = (status, body) => {
      res.writeHead(status, { "Content-Type": "application/json" })
      res.end(JSON.stringify(body))
    }
    if (url.pathname === "/shelly") return send(200, info)
    const method = methods[url.pathname.replace("/rpc/", "")]
    if (!method) return send(404, { code: 404, message: "No handler" })
    send(200, method(Object.fromEntries(url.searchParams)))
  })

  server.on("upgrade", (req, socket) => {
    const accept = createHash("sha1")
      .update(`${req.headers["sec-websocket-key"]}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`)
      .digest("base64")
    socket.write(
      `HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`
    )
    let rest = Buffer.alloc(0)
    let peer
    const tell = (message) => socket.write(frame(TEXT, Buffer.from(JSON.stringify({ dst: peer, ...message }))))
    sockets.add(socket)
    listeners.add(tell)
    const gone = () => {
      sockets.delete(socket)
      listeners.delete(tell)
    }
    socket.on("close", gone)
    socket.on("error", gone)
    socket.on("data", (chunk) => {
      let got
      ;[got, rest] = frames(Buffer.concat([rest, chunk]))
      for (const { opcode, data } of got) {
        if (opcode === CLOSE) socket.end(frame(CLOSE, data))
        else if (opcode === PING) socket.write(frame(PONG, data))
        else if (opcode === TEXT) {
          const call = JSON.parse(data.toString())
          peer = call.src
          const method = methods[call.method]
          const answer = method
            ? { result: method(call.params ?? {}) }
            : { error: { code: 404, message: `No handler for ${call.method}` } }
          tell({ id: call.id, src: id, ...answer })
        }
      }
    })
  })

  await new Promise((ready) => server.listen(0, "0.0.0.0", ready))
  return {
    port: server.address().port,
    id,
    on: () => on,
    close: () => {
      for (const s of sockets) s.destroy()
      server.close()
    },
  }
}
