package com.breezone.app.data

/** A number of a device drawn over time. */
data class Measure(
    val field: String,
    /** The measures of several devices with the same key go on one chart ("room_temp" too is a temperature). */
    val key: String,
    val label: String,
    val unit: String,
    /** What is asked, drawn dashed beside what is measured. */
    val setpoint: Boolean,
    /** Shown on a room only when asked: what is commanded (a brightness, a volume), or a detail. */
    val extra: Boolean,
)

const val TEMPERATURE_KEY = "temperature"
private const val VALUE_KEY = "value "
private val DETAILS = setOf("battery", "voltage", "current", "power_a", "power_b", "power_c", "pressure", "illuminance")
private val ROOM_ORDER = listOf(TEMPERATURE_KEY, "humidity", "co2", "power")

val CatalogField.isNumber get() = type == "number" || type == "integer"

/** The measures of a device kept in history: not its energy counters, which only ever rise. */
fun DeviceView.measures(catalog: List<CatalogTrait>): List<Measure> {
    val out = mutableListOf<Measure>()
    for (id in traits) {
        val trait = catalog.traitOf(id) ?: continue
        val commanded = trait.actions.flatMapTo(HashSet()) { a -> a.params.map { it.name } }
        for (f in trait.state) {
            if (!f.isNumber || !f.history || f.unit == "kWh" || out.any { it.field == f.name }) continue
            val unit = f.resolvedBy(state).unit.orEmpty()
            val setpoint = f.name == "setpoint"
            out += Measure(
                field = f.name,
                key = when {
                    f.name == "room_temp" || setpoint -> TEMPERATURE_KEY
                    f.name == "value" -> VALUE_KEY + unit
                    else -> f.name
                },
                label = f.label.text().ifEmpty { f.name },
                unit = unit,
                setpoint = setpoint,
                extra = !setpoint && (f.name in commanded || f.name in DETAILS),
            )
        }
    }
    return out
}

/** The measures of a device by unit: one chart with an axis on each side for two units, a chart per unit beyond. */
fun deviceCharts(measures: List<Measure>): List<List<Measure>> {
    val byUnit = measures.groupBy { it.unit }
    return if (byUnit.size > 2) byUnit.values.toList() else listOf(measures).filter { it.isNotEmpty() }
}

data class RoomLine(val device: DeviceView, val measure: Measure)

data class RoomChart(val key: String, val lines: List<RoomLine>) {
    val unit get() = lines.first().measure.unit
    val extra get() = lines.first().measure.extra
    /** A generic sensor's value: its field name says nothing of what it measures. */
    val generic get() = key.startsWith(VALUE_KEY)
}

/** The charts of a room: one per measure, a line per device that has it. */
fun roomCharts(devices: List<DeviceView>, catalog: List<CatalogTrait>): List<RoomChart> =
    devices
        .flatMap { d -> d.measures(catalog).map { RoomLine(d, it) } }
        // The temperature of an inverter is its own, not that of the room.
        .filterNot { it.measure.key == TEMPERATURE_KEY && it.device.has(TraitIds.SOLAR_INVERTER) }
        .groupBy { it.measure.key }
        .map { (key, lines) -> RoomChart(key, lines) }
        .sortedBy { c -> ROOM_ORDER.indexOf(c.key).let { if (it < 0) ROOM_ORDER.size else it } }
