import { describe, expect, it } from "vitest"
import type { TraitField, TraitInfo } from "@/lib/api"
import { deviceCharts, measuresOf, roomCharts } from "./measures"

const field = (name: string, unit?: string, more = {}): TraitField => ({
  name,
  type: "number",
  unit,
  label: { fr: name, en: name, es: name },
  ...more,
})
const trait = (
  name: string,
  state: TraitField[],
  commanded: TraitField[] = []
): TraitInfo => ({
  trait: name,
  version: 1,
  label: { fr: name, en: name, es: name },
  state,
  actions: commanded.length
    ? [{ name: "set", label: { fr: "", en: "", es: "" }, params: commanded }]
    : [],
})
const traits = [
  trait(
    "climate.zone",
    [
      field("room_temp", "°C"),
      field("humidity", "%"),
      field("setpoint", "°C"),
      field("battery", "%", { history: false }),
    ],
    [field("setpoint", "°C")]
  ),
  trait("environment.sensor", [
    field("temperature", "°C"),
    field("humidity", "%"),
    field("co2", "ppm"),
  ]),
  trait("light", [field("brightness", "%")], [field("brightness", "%")]),
  trait("energy.power", [field("power", "W")]),
  trait("energy.meter", [field("energy_in", "kWh")]),
  trait("solar.inverter", [field("temperature", "°C")]),
  trait("generic.sensor", [field("value", undefined, { unit_from: "unit" })]),
]
const device = (id: number, t: string[], state = {}) => ({
  id,
  name: `d${id}`,
  traits: t.map((x) => `${x}@1`),
  state,
})

describe("the measures of a device", () => {
  it("leave out its counters and what has no history", () => {
    expect(
      measuresOf(device(1, ["energy.power", "energy.meter"]), traits).map(
        (m) => m.field
      )
    ).toEqual(["power"])
    expect(
      measuresOf(device(1, ["climate.zone"]), traits).map((m) => m.field)
    ).toEqual(["room_temp", "humidity", "setpoint"])
  })

  it("share a chart up to two units, then have one per unit", () => {
    const zone = measuresOf(device(1, ["climate.zone"]), traits)
    expect(deviceCharts(zone)).toHaveLength(1)
    const sensor = measuresOf(device(2, ["environment.sensor"]), traits)
    expect(deviceCharts(sensor)).toHaveLength(3)
    expect(deviceCharts([])).toEqual([])
  })
})

describe("the charts of a room", () => {
  const charts = roomCharts(
    [
      device(1, ["light"]),
      device(2, ["energy.power"]),
      device(3, ["climate.zone"]),
      device(4, ["environment.sensor"]),
      device(5, ["solar.inverter"]),
      device(6, ["generic.sensor"], { unit: "L" }),
      device(7, ["generic.sensor"], { unit: "bar" }),
    ],
    traits
  )
  const lines = (key: string) =>
    charts
      .find((c) => c.key === key)
      ?.lines.map((l) => [l.device.id, l.measure.field])

  it("put the same measure of several devices together, one line each", () => {
    expect(lines("temperature")).toEqual([
      [3, "room_temp"],
      [3, "setpoint"],
      [4, "temperature"],
    ])
    expect(lines("humidity")).toEqual([
      [3, "humidity"],
      [4, "humidity"],
    ])
  })

  it("come with the climate first, and what is commanded aside", () => {
    expect(charts.slice(0, 4).map((c) => c.key)).toEqual([
      "temperature",
      "humidity",
      "co2",
      "power",
    ])
    expect(charts.filter((c) => c.extra).map((c) => c.key)).toEqual([
      "brightness",
    ])
  })

  it("tell apart two measures of the same name by their unit", () => {
    const same = [
      trait("light", [
        { ...field("brightness", "%"), label: field("x").label },
      ]),
      trait("energy.power", [
        { ...field("current", "A"), label: field("x").label },
      ]),
    ]
    const labels = roomCharts(
      [device(1, ["light"]), device(2, ["energy.power"])],
      same
    ).map((c) => c.label)
    expect(labels).toEqual(["x (%)", "x (A)"])
  })

  it("never mix two units of a generic measure", () => {
    expect(lines("value L")).toEqual([[6, "value"]])
    expect(lines("value bar")).toEqual([[7, "value"]])
  })
})
