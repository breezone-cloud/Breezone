import { beforeEach, describe, expect, it } from "vitest"
import type {
  Automation,
  DeviceView,
  EnergyDay,
  EnergyLive,
  Installation,
} from "@/lib/api"
import { allRead } from "@/components/home3d/level-models"
import {
  openingHolds,
  roomAt,
  spills,
  type HomePlanView,
} from "@/lib/home-plan"
import { traits } from "@/demo/catalog"
import { answer, type Answer } from "@/demo/server"

const ask = (method: string, address: string, body?: unknown) => {
  const url = new URL(address, "http://demo")
  return answer({
    method,
    path: url.pathname,
    query: url.searchParams,
    body: () => body ?? {},
  })
}
const get = async <T>(address: string) => {
  const { status, body } = await ask("GET", address)
  expect(status, address).toBe(200)
  return body as T
}
const devices = () => get<DeviceView[]>("/api/devices")
const device = async (id: number) => (await devices()).find((d) => d.id === id)!

describe("the demonstration's server", () => {
  let all: DeviceView[]
  beforeEach(async () => {
    all = await devices()
  })

  it("gives each device traits, fields and values of the catalog", () => {
    for (const d of all) {
      const fields = d.traits.flatMap((id) => {
        const trait = traits.find((t) => `${t.trait}@${t.version}` === id)
        expect(trait, `${d.name}: ${id}`).toBeDefined()
        return trait!.state
      })
      for (const [name, value] of Object.entries(d.state ?? {})) {
        const field = fields.find((f) => f.name === name)
        expect(field, `${d.name}: ${name}`).toBeDefined()
        if (field!.type === "enum" && value !== null)
          expect(field!.values, `${d.name}: ${name}`).toContain(value)
      }
    }
  })

  it("has no id twice", () => {
    expect(new Set(all.map((d) => d.id)).size).toBe(all.length)
  })

  it("balances the energy, now and over the day", async () => {
    const live = await get<EnergyLive>("/api/energy/live")
    expect(live.home).toBe(live.grid! + live.solar! - live.battery!)
    const day = await get<EnergyDay>("/api/energy/day")
    for (const p of day.points)
      expect(p.home).toBe(p.grid! + p.solar! - p.battery!)
  })

  it("does what it is told", async () => {
    await ask("POST", "/api/devices/101/actions", {
      trait: "light",
      action: "set",
      params: { on: false },
    })
    expect((await device(101)).state?.on).toBe(false)
    await ask("POST", "/api/devices/123/actions", {
      trait: "switch.relay",
      action: "set",
      params: { on: true },
    })
    expect((await device(123)).state?.power).toBe(1800)
    await ask("PATCH", "/api/installations/1/zones/1/1", { setpoint: 22 })
    const [home] = await get<Installation[]>("/api/status")
    expect(home.zones[0].setpoint).toBe(22)
    expect((await device(141)).state?.setpoint).toBe(22)
  })

  it("names only devices that exist in its automations", async () => {
    const ids = new Set(all.map((d) => d.id))
    for (const a of await get<Automation[]>("/api/automations"))
      for (const s of [...a.actions, ...a.else])
        if ("device_id" in s) expect(ids, a.name).toContain(s.device_id)
  })

  it("places every device in a plan that holds", async () => {
    const { plan } = await get<HomePlanView>("/api/home/plan")
    const ids = new Set(all.map((d) => d.id))
    expect(allRead(plan!)).toBe(true)
    for (const b of plan!.buildings) {
      expect(spills(b, plan!.site)).toBe(false)
      for (const l of b.levels)
        for (const o of l.openings)
          expect(openingHolds(l.rooms, o), `${l.id} ${o.id}`).toBe(true)
    }
    for (const d of plan!.devices) expect(ids).toContain(d.device_id)
    const ground = plan!.buildings[0].levels[0]
    expect(roomAt(ground, [2, 2])?.room_id).toBe(1)
  })

  it("answers the history of the devices that have one", async () => {
    const charted = await get<{ device_id: number; fields: string[] }[]>(
      "/api/devices/charted"
    )
    for (const { device_id, fields } of charted) {
      const { series } = await get<{ series: Record<string, unknown[]> }>(
        `/api/devices/${device_id}/history?hours=24&points=48`
      )
      for (const f of fields)
        expect(series[f].length, `${device_id} ${f}`).toBeGreaterThan(40)
    }
  })

  it("refuses what it cannot simulate", async () => {
    const refused: Answer[] = await Promise.all([
      ask("POST", "/api/sources", {}),
      ask("PUT", "/api/accounts/hue", {}),
      ask("POST", "/api/users", {}),
      ask("POST", "/api/system/update"),
      ask("DELETE", "/api/installations/1"),
      ask("PUT", "/api/me/password", {}),
    ])
    expect(refused.map((r) => r.status)).toEqual(refused.map(() => 403))
  })
})
