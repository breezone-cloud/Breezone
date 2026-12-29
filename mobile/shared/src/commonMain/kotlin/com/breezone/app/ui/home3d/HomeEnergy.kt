package com.breezone.app.ui.home3d

import androidx.compose.ui.graphics.Color
import com.breezone.app.data.ChargerShown
import com.breezone.app.data.DeviceView
import com.breezone.app.data.EnergyLive
import com.breezone.app.data.EvChargerState
import com.breezone.app.data.HomePlan
import com.breezone.app.data.shown
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.math.sqrt

// The energy of the home on its plan, as on the web (`web/src/lib/home-energy.ts`), but nothing moves.

internal enum class Flow(val id: String, val tint: Color) {
    Solar("solar", Color(0xFFFFC94D)),
    Grid("grid", Color(0xFF8FA6FF)),
    Battery("battery", Color(0xFF5BE08A)),
    Car("car", Color(0xFF5FD0C3)),
    Home("home", Color(0xFFFF9A55)),
}

internal data class EnergyUse(val name: String, val room: String?, val power: Double)

internal data class HomeEnergy(
    /** W, for what is measured. Grid: drawn from it; battery: charging. */
    val power: Map<Flow, Double>,
    /** The charge of the battery, in %. */
    val soc: Double?,
    /** The car is plugged in. */
    val plugged: Boolean,
    /** W by room of the plan. */
    val rooms: Map<String, Double>,
    val uses: List<EnergyUse>,
    /** What no measure tells. */
    val other: Double?,
)

/** Under this, nothing flows. */
internal const val IDLE = 5.0

private fun DeviceView.number(name: String) = state?.get(name)?.let { v -> runCatching { v.jsonPrimitive.doubleOrNull }.getOrNull() }

/**
 * What the measures say now; null while they give no figure. [placed]: the room of the devices on the plan, null outside.
 * The measures are those of this server: what another one shares is left out.
 */
internal fun homeEnergy(plan: HomePlan, live: EnergyLive?, shared: List<DeviceView>, placed: Map<Long, String?>): HomeEnergy? {
    if (live == null) return null
    val devices = shared.filter { it.nodeId == null }
    val power = LinkedHashMap<Flow, Double>()
    listOf(Flow.Solar to live.solar, Flow.Grid to live.grid, Flow.Battery to live.battery, Flow.Home to live.home).forEach { (f, w) -> if (w != null) power[f] = w }
    if (power.isEmpty() && live.consumers.isEmpty()) return null
    val chargers = devices.filter { it.available && it.hasTrait("ev.charger") }
    if (chargers.isNotEmpty()) power[Flow.Car] = chargers.sumOf { abs(it.number("power") ?: 0.0) }

    val rooms = plan.buildings.flatMap { b -> b.levels.flatMap { it.rooms } }
    fun ofRoom(id: Long?) = id?.let { rooms.firstOrNull { r -> r.roomId == it }?.id }
    // A line told late says nothing of now.
    val uses = live.consumers.filter { it.measuredAt == null && (it.power ?: 0.0) > 0 }.map { c ->
        val id = c.deviceId
        val room = when {
            id == null -> ofRoom(c.roomId)
            id in placed -> placed[id]
            else -> ofRoom(devices.firstOrNull { it.id == id }?.roomId)
        }
        EnergyUse(c.name, room, c.power ?: 0.0)
    }
    return HomeEnergy(
        power = power,
        soc = devices.filter { it.available && it.hasTrait("energy.battery") }.mapNotNull { it.number("soc") }.takeIf { it.isNotEmpty() }?.average(),
        plugged = chargers.any { d -> d.stateAs(EvChargerState.serializer())?.shown in setOf(ChargerShown.Charging, ChargerShown.Plugged, ChargerShown.Paused) },
        rooms = uses.filter { it.room != null }.groupBy { it.room!! }.mapValues { (_, all) -> all.sumOf { it.power } },
        uses = uses,
        other = live.other?.takeIf { it > 0 },
    )
}

/**
 * What the energy changes in the picture: rounded, for the home to be drawn again only when it shows.
 * [ways]: which way each line goes, 0 at rest; [soc]: in twentieths; [heat]: the rooms, in eighths of the one that uses the most.
 */
internal data class StagedEnergy(val ways: Map<Flow, Int>, val soc: Int?, val heat: Map<String, Int>)

internal fun HomeEnergy.staged(): StagedEnergy {
    val top = rooms.values.maxOrNull() ?: 1.0
    return StagedEnergy(
        ways = power.mapValues { (_, w) -> if (abs(w) < IDLE) 0 else if (w < 0) -1 else 1 },
        soc = soc?.let { (it / 5).roundToInt().coerceIn(0, 20) },
        heat = rooms.filterValues { it >= 1 }.mapValues { (_, w) -> (w / top * 8).roundToInt().coerceIn(1, 8) },
    )
}

private const val GROUND = -0.06f

/** A line of the land: the one worked out by the web, else straight from the meter to a charger that stands alone. */
internal fun SceneEnergy.pathOf(flow: Flow, charger: FloatArray?): List<FloatArray>? {
    paths[flow.id]?.map { it.toFloatArray() }?.takeIf { way -> way.size > 1 && way.all { it.size == 3 } }?.let { return it }
    val meter = labels["meter"]
    if (flow != Flow.Car || charger == null || meter?.size != 3) return null
    return listOf(floatArrayOf(meter[0], GROUND, meter[2]), floatArrayOf(charger[0], GROUND, charger[2]))
}

private const val RADIUS = 0.05f
private const val SIDES = 6
private const val APART = 1.7f

private operator fun FloatArray.minus(o: FloatArray) = floatArrayOf(this[0] - o[0], this[1] - o[1], this[2] - o[2])
private fun along(p: FloatArray, u: FloatArray, k: Float) = floatArrayOf(p[0] + u[0] * k, p[1] + u[1] * k, p[2] + u[2] * k)
private fun FloatArray.long() = sqrt(this[0] * this[0] + this[1] * this[1] + this[2] * this[2])

private class Shape {
    val at = ArrayList<Float>()
    val index = ArrayList<Int>()

    private fun put(p: FloatArray) = (at.size / 3).also { at.addAll(p.toList()) }

    /** From a point to another, as wide as said at each end. */
    fun cone(a: FloatArray, b: FloatArray, ra: Float, rb: Float) {
        val d = b - a
        val l = d.long()
        if (l < 1e-4f) return
        val u = floatArrayOf(d[0] / l, d[1] / l, d[2] / l)
        val side = (if (abs(u[1]) > 0.9f) floatArrayOf(1f, 0f, 0f) else floatArrayOf(0f, 1f, 0f)).let { cross(u, it) }.let { s -> s.long().let { floatArrayOf(s[0] / it, s[1] / it, s[2] / it) } }
        val other = cross(u, side)
        fun ring(p: FloatArray, r: Float) = List(SIDES) { i ->
            val t = (2 * PI * i / SIDES).toFloat()
            put(along(along(p, side, r * cos(t)), other, r * sin(t)))
        }
        val (from, to) = ring(a, ra) to ring(b, rb)
        val (start, end) = put(a) to put(b)
        for (i in 0 until SIDES) {
            val j = (i + 1) % SIDES
            index += listOf(from[i], from[j], to[j], from[i], to[j], to[i], start, from[j], from[i], end, to[i], to[j])
        }
    }

    fun dots() = flat(at.toFloatArray(), index.toIntArray())
}

private fun cross(a: FloatArray, b: FloatArray) = floatArrayOf(a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])

/** A surface of one colour: what `spot` draws in its middle. */
private fun flat(at: FloatArray, index: IntArray) = Dots(at, upward(at.size / 3), FloatArray(at.size / 3 * 2) { 0.5f }, index)

internal fun tube(way: List<FloatArray>): Dots = Shape().apply { way.zipWithNext().forEach { (a, b) -> cone(a, b, RADIUS, RADIUS) } }.dots()

/** Along a line, which way the energy goes. */
internal fun arrows(way: List<FloatArray>, back: Boolean): Dots {
    val points = if (back) way.asReversed() else way
    val legs = points.zipWithNext().map { (a, b) -> Triple(a, b, (b - a).long()) }.filter { it.third > 1e-4f }
    val length = legs.sumOf { it.third.toDouble() }.toFloat()
    val count = (length / APART).roundToInt().coerceAtLeast(1)
    val shape = Shape()
    for (i in 0 until count) {
        var left = length * (i + 0.5f) / count
        val (a, b, l) = legs.firstOrNull { leg -> (left <= leg.third).also { if (!it) left -= leg.third } } ?: continue
        val d = b - a
        val u = floatArrayOf(d[0] / l, d[1] / l, d[2] / l)
        // Whole on its leg: it would stick out at a corner.
        val at = if (l > 0.4f) left.coerceIn(0.2f, l - 0.2f) else l / 2
        shape.cone(along(a, u, at - 0.2f), along(a, u, at + 0.2f), 0.17f, 0.01f)
    }
    return shape.dots()
}

/** The floor of a room, as triangles seen from above. */
internal fun floorOf(poly: List<List<Double>>, y: Float): Dots? {
    val all = poly.filter { it.size >= 2 }
    if (all.size < 3) return null
    fun turn(a: List<Double>, b: List<Double>, c: List<Double>) = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    val area = all.indices.sumOf { i -> all[i].let { a -> all[(i + 1) % all.size].let { b -> a[0] * b[1] - b[0] * a[1] } } }
    // Seen from above, z goes down: a positive area turns clockwise.
    val order = if (area > 0) all else all.asReversed()
    val left = order.indices.toMutableList()
    val index = ArrayList<Int>()
    while (left.size > 3) {
        val ear = left.indices.firstOrNull { i ->
            val (a, b, c) = Triple(left[(i + left.size - 1) % left.size], left[i], left[(i + 1) % left.size])
            turn(order[a], order[b], order[c]) > 1e-9 && left.none { p ->
                p != a && p != b && p != c && turn(order[a], order[b], order[p]) >= 0 && turn(order[b], order[c], order[p]) >= 0 && turn(order[c], order[a], order[p]) >= 0
            }
        // Three points in line, or a drawing that crosses itself.
        } ?: 0
        val (a, b, c) = Triple(left[(ear + left.size - 1) % left.size], left[ear], left[(ear + 1) % left.size])
        index += listOf(a, c, b)
        left.removeAt(ear)
    }
    index += listOf(left[0], left[2], left[1])
    val at = FloatArray(order.size * 3) { i -> if (i % 3 == 1) y else order[i / 3][if (i % 3 == 0) 0 else 1].toFloat() }
    return flat(at, index.toIntArray())
}
