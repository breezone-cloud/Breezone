// Moving a home from another box: what the server reads of its backup, and what it imports.
import { appUrl } from "@/lib/base"
import { ApiError, getAccessToken, request, type Room } from "@/lib/api"
import { lang } from "@/lib/i18n"
import type { ImportSource } from "@/lib/import-sources"

export type Words = { fr: string; en: string; es: string }

export type ImportNeed = "account" | "pair" | "address"

export type ImportIntegration = {
  id: string
  /** The domain in Home Assistant, whatever the box. */
  domain: string
  title: string
  host: string | null
  devices: number
  module: string | null
  module_name: Words | null
  radio: RadioKind | null
  status: "ready" | "install" | "reconnect" | "radio" | "unsupported"
  need: ImportNeed | null
}

export type ImportRoom = {
  id: string
  name: string
  floor: string | null
  devices: number
}

/** A radio container of Breezone: not found, there but not set up, or in use. */
export type RadioState = "missing" | "waiting" | "ready"

/** `null`: this home has no use for it. */
export type RadioContainers = {
  zigbee: RadioState | null
  zwave: RadioState | null
  matter: RadioState | null
  thread: RadioState | null
}

export type RadioKind = "zigbee2mqtt" | "zha" | "zwave_js" | "matter"

/** The container of Breezone that takes over a radio network. */
export const containerOf = (kind: RadioKind) =>
  kind === "zwave_js" ? "zwave" : kind === "matter" ? "matter" : "zigbee"

/** What Breezone has no module for: brands and models only. */
export type ImportMissing = {
  source: ImportSource
  box_version: string | null
  breezone: string
  system: string
  integrations: { domain: string; devices: number; models: string[] }[]
  /** Those Breezone knows; no module: a radio network. */
  known: {
    domain: string
    module: string | null
    version: string | null
    devices: number
    status: "ready" | "install" | "reconnect" | "radio" | "unsupported"
  }[]
  /** The other modules installed here. */
  modules: { id: string; version: string }[]
  totals: {
    rooms: number
    devices: number
    scenes: number
    scenes_understood: number
    automations: number
    automations_understood: number
  }
}

export type ImportReport = {
  id: string
  source: ImportSource
  home: { name: string | null; version: string | null; encrypted: boolean }
  floors: { id: string; name: string }[]
  rooms: ImportRoom[]
  devices: { total: number; taken: number }
  integrations: ImportIntegration[]
  radios: {
    zigbee2mqtt: number
    zha: number
    zwave_js: number
    matter: number
    zigbee2mqtt_config: boolean
  }
  /** `actions`: how much of it Breezone can set; none, and it is not taken over. */
  scenes: {
    id: string
    name: string
    entities: number
    actions: number
    reason: Words | null
  }[]
  /** `reason`: why it cannot be taken over. */
  automations: {
    id: string
    name: string
    enabled: boolean
    reason: Words | null
  }[]
  /** `files`: the text files the home is described in, which are not read. */
  left: { history: boolean; addons: string[]; files: string[] }
  missing: ImportMissing
  containers: RadioContainers
}

export type ImportTask = {
  key: string
  kind: ImportNeed | "module" | "refused" | RadioKind | "scenes" | "automations"
  title: string | null
  module: string | null
  devices: number
  names: string[]
  /** Scenes and automations not taken over, or not whole, and why. */
  notes: { name: string; reason: Words }[]
  error: Words | null
  done: boolean
}

export type ImportRun = {
  home: string | null
  started_at: number
  finished_at: number | null
  running: boolean
  interrupted: boolean
  rooms: { created: number; merged: number }
  modules: string[]
  integrations: { total: number; done: number }
  already: number
  devices: { expected: number; found: number; placed: number }
  /** The sources that have not answered yet, by name. */
  silent: string[]
  missing: ImportMissing
  routines: number
  automations: number
  /** The scenes and the automations that wait for their devices, by name. */
  pending: string[]
  tasks: ImportTask[]
  containers: RadioContainers
}

export const importApi = {
  last: () => request<ImportRun | null>("GET", "/api/import/last"),
  run: (
    id: string,
    choice: {
      rooms: { id: string; name: string }[]
      integrations: string[]
      scenes: string[]
      automations: string[]
    }
  ) => request<ImportRun>("POST", `/api/import/${id}/run`, choice),
  setTask: (key: string, done: boolean) =>
    request<ImportRun>(
      "PUT",
      `/api/import/last/tasks/${encodeURIComponent(key)}`,
      { done }
    ),
  forget: (id: string) => request<void>("DELETE", `/api/import/${id}`),
}

/**
 * Sends a backup and gives its report. `fetch` does not tell how far a file is sent, and a backup
 * can be several gigabytes: hence the older request.
 */
export async function analyzeBackup(
  source: ImportSource,
  file: File,
  key: string,
  onSent: (bytes: number) => void,
  signal: AbortSignal
): Promise<ImportReport> {
  const token = await getAccessToken()
  return new Promise((resolve, reject) => {
    const xhr = new XMLHttpRequest()
    xhr.open("POST", appUrl(`/api/import/analyze?source=${source}`))
    xhr.setRequestHeader("Content-Type", "application/octet-stream")
    xhr.setRequestHeader("Accept-Language", lang())
    if (token) xhr.setRequestHeader("Authorization", `Bearer ${token}`)
    if (key) xhr.setRequestHeader("Breezone-Backup-Key", key)
    xhr.upload.onprogress = (e) => onSent(e.loaded)
    xhr.onload = () => {
      let data: Record<string, unknown> = {}
      try {
        data = JSON.parse(xhr.responseText) as Record<string, unknown>
      } catch {
        /* not JSON */
      }
      if (xhr.status === 200) resolve(data as unknown as ImportReport)
      else
        reject(
          new ApiError(
            xhr.status,
            typeof data.error === "string" ? data.error : xhr.statusText,
            data
          )
        )
    }
    xhr.onerror = () => reject(new TypeError("network error"))
    xhr.onabort = () => reject(new DOMException("aborted", "AbortError"))
    signal.addEventListener("abort", () => xhr.abort())
    xhr.send(file)
  })
}

const same = (a: string, b: string) =>
  a.trim().toLowerCase() === b.trim().toLowerCase()

export type RoomPlan = { id: string; name: string; exists: boolean }

/**
 * The name each room of the other box takes here: that of the room it already is, else its own, after
 * its floor when asked (two floors may each have a « Couloir »).
 */
export function planRooms(
  rooms: ImportRoom[],
  here: Pick<Room, "name">[],
  withFloors: boolean
): RoomPlan[] {
  return rooms.map((r) => {
    const long = r.floor ? `${r.floor} · ${r.name}` : r.name
    const twin = rooms.some((o) => o.id !== r.id && same(o.name, r.name))
    const known = here.find(
      (h) => same(h.name, long) || (!twin && same(h.name, r.name))
    )
    if (known) return { id: r.id, name: known.name, exists: true }
    return { id: r.id, name: withFloors ? long : r.name, exists: false }
  })
}

/** Those the import can add, a module taking each over. */
export const importable = (i: ImportIntegration) =>
  i.module !== null && i.status !== "radio" && i.status !== "unsupported"

/** The scenes Breezone can set, in part at least. */
export const importableScenes = (r: ImportReport) =>
  r.scenes.filter((s) => s.actions > 0)

export const importableAutomations = (r: ImportReport) =>
  r.automations.filter((a) => a.reason === null)
