// A real Home Assistant, driven as its own web page does: its first run, its integrations, its rooms,
// its backups.
const CLIENT = "http://breezone-e2e.test/"

export class HomeAssistant {
  #base
  #token
  #socket
  #next = 1
  #waiting = new Map()

  constructor(base) {
    this.#base = base
  }

  async #post(path, body, authorized = true) {
    return this.rest("POST", path, body, authorized)
  }

  async rest(method, path, body, authorized = true) {
    const r = await fetch(this.#base + path, {
      method,
      headers: {
        "Content-Type": "application/json",
        ...(authorized && { Authorization: `Bearer ${this.#token}` }),
      },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
    const text = await r.text()
    if (!r.ok) throw new Error(`Home Assistant, ${method} ${path}: HTTP ${r.status} ${text}`)
    return text ? JSON.parse(text) : null
  }

  /** The first run: its owner, then the pages that follow. */
  async setUp(name) {
    const { auth_code } = await this.#post(
      "/api/onboarding/users",
      { name: "Test", username: "test", password: "motdepasse1", client_id: CLIENT, language: "fr" },
      false
    )
    const r = await fetch(`${this.#base}/auth/token`, {
      method: "POST",
      body: new URLSearchParams({ grant_type: "authorization_code", code: auth_code, client_id: CLIENT }),
    })
    if (!r.ok) throw new Error(`Home Assistant refuses the login: HTTP ${r.status}`)
    this.#token = (await r.json()).access_token
    await this.#connect()
    await this.ask("config/core/update", { location_name: name, language: "fr", country: "FR", time_zone: "Europe/Paris" })
    await this.#post("/api/onboarding/core_config", {})
    await this.#post("/api/onboarding/analytics", {})
    await this.#post("/api/onboarding/integration", { client_id: CLIENT, redirect_uri: CLIENT })
  }

  async #connect() {
    this.#socket = new WebSocket(`${this.#base.replace("http", "ws")}/api/websocket`)
    await new Promise((resolve, reject) => {
      this.#socket.onerror = () => reject(new Error("no WebSocket with Home Assistant"))
      this.#socket.onmessage = ({ data }) => {
        const m = JSON.parse(data)
        if (m.type === "auth_required") {
          this.#socket.send(JSON.stringify({ type: "auth", access_token: this.#token }))
        } else if (m.type === "auth_ok") resolve()
        else if (m.type === "auth_invalid") reject(new Error("Home Assistant refuses the token"))
        else if (m.type === "result") {
          const { resolve: ok, reject: no, type } = this.#waiting.get(m.id)
          this.#waiting.delete(m.id)
          if (m.success) ok(m.result)
          else no(new Error(`Home Assistant, ${type}: ${m.error.message}`))
        }
      }
    })
  }

  /** A command of its WebSocket. */
  ask(type, fields = {}) {
    const id = this.#next++
    return new Promise((resolve, reject) => {
      this.#waiting.set(id, { resolve, reject, type })
      this.#socket.send(JSON.stringify({ id, type, ...fields }))
    })
  }

  /** Adds an integration, each step of its form filled in with the answer of that name. */
  async add(domain, answers) {
    const path = "/api/config/config_entries/flow"
    let step = await this.#post(path, { handler: domain, show_advanced_options: false })
    for (let i = 0; i < 8; i++) {
      if (step.type === "create_entry") return step.result
      if (step.type === "abort") throw new Error(`${domain}: refused (${step.reason})`)
      const errors = Object.values(step.errors ?? {})
      if (errors.length) throw new Error(`${domain}, step ${step.step_id}: ${errors.join(", ")}`)
      const answer = answers[step.step_id]
      if (!answer) throw new Error(`${domain}: nothing to answer to its step ${step.step_id} (${step.type})`)
      step = await this.#post(`${path}/${step.flow_id}`, answer)
    }
    throw new Error(`${domain}: its form does not end`)
  }

  devices() {
    return this.ask("config/device_registry/list")
  }

  /** What the import must leave as it is. */
  async registries() {
    const [entries, devices, areas, floors] = await Promise.all([
      this.ask("config_entries/get"),
      this.devices(),
      this.ask("config/area_registry/list"),
      this.ask("config/floor_registry/list"),
    ])
    return {
      entries: entries.map((e) => [e.domain, e.title, e.state]).sort(),
      devices: devices.map((d) => [d.name_by_user ?? d.name, d.area_id, d.disabled_by]).sort(),
      areas,
      floors,
    }
  }

  async state(entity) {
    return (await this.rest("GET", `/api/states/${entity}`)).state
  }

  /** The switch of a device. */
  async switchOf(device) {
    const all = await this.ask("config/entity_registry/list")
    return all.find((e) => e.device_id === device && e.entity_id.startsWith("switch."))?.entity_id
  }

  /** Makes a full backup and gives its file. */
  async backup(name, password) {
    const agent = "backup.local"
    const known = new Set((await this.ask("backup/info")).backups.map((b) => b.backup_id))
    await this.ask("backup/generate", { agent_ids: [agent], name, include_database: true, ...(password && { password }) })
    for (let i = 0; i < 240; i++) {
      const { backups, state } = await this.ask("backup/info")
      const made = backups.find((b) => !known.has(b.backup_id))
      if (made && state === "idle") {
        const r = await fetch(`${this.#base}/api/backup/download/${made.backup_id}?agent_id=${agent}`, {
          headers: { Authorization: `Bearer ${this.#token}` },
        })
        if (!r.ok) throw new Error(`the backup does not download: HTTP ${r.status}`)
        return Buffer.from(await r.arrayBuffer())
      }
      await new Promise((r) => setTimeout(r, 500))
    }
    throw new Error("the backup does not end")
  }

  close() {
    this.#socket?.close()
  }
}
