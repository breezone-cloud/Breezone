package com.breezone.app.data

import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.LocalDate
import kotlinx.datetime.TimeZone
import kotlinx.datetime.atStartOfDayIn
import kotlinx.datetime.minus
import kotlinx.datetime.plus
import kotlinx.datetime.toLocalDateTime
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.round
import kotlin.math.sin
import kotlin.time.Clock
import kotlin.time.Instant

/**
 * The energy of the demonstration's home: powers that follow the time of day, so that the figures
 * of now, the curves and the totals agree. The web's demonstration uses the same (`web/src/demo/energy.ts`).
 */
internal object DemoEnergy {
    const val GRID = 121L
    const val WATER_HEATER = 123L
    const val CHARGER = 124L
    const val INVERTER = 125L
    const val BATTERY = 126L
    const val WASHER = 171L
    const val TV_PLUG = 172L
    const val FRIDGE = 173L
    const val TOWEL_RAIL = 181L
    const val BEDROOM_HEATER = 182L

    /** The history goes back that far (days). */
    const val DAYS = 400
    const val CAPACITY = 10_000.0
    private const val STEP = 900L
    private const val BATTERY_MAX = 2_500.0
    private const val NIGHT_CHARGE = 7_360.0

    private val measured = listOf(WATER_HEATER, WASHER, TV_PLUG, FRIDGE, TOWEL_RAIL, BEDROOM_HEATER)
    private val consumers = listOf(CHARGER) + measured

    /** A day and its bounds: reading the time zone for every point would take seconds. */
    private class Day(val date: LocalDate, val start: Long, val end: Long)

    private var current: Day? = null
    private var other: Day? = null
    private operator fun Day.contains(ts: Long) = ts in start until end

    private fun dayOf(date: LocalDate) = Day(date, startOf(date), startOf(date.plus(1, DateTimeUnit.DAY)))
    private fun dayAt(ts: Long): Day {
        current?.takeIf { ts in it }?.let { return it }
        other?.takeIf { ts in it }?.let { return it }
        return dayOf(Instant.fromEpochSeconds(ts).toLocalDateTime(TimeZone.currentSystemDefault()).date).also { other = it }
    }

    private fun todayDay(): Day = now().let { t -> current?.takeIf { t in it } ?: dayAt(t).also { current = it } }

    fun now() = Clock.System.now().epochSeconds
    fun today(): LocalDate = todayDay().date
    fun startOf(day: LocalDate) = day.atStartOfDayIn(TimeZone.currentSystemDefault()).epochSeconds
    fun midnight() = todayDay().start
    fun hourOf(ts: Long) = Moment(ts).hour
    fun r1(v: Double) = round(v * 10) / 10

    /** A time, with its day and its hour of the home: read once for all the powers of a point. */
    private class Moment(val ts: Long, day: Day = dayAt(ts)) {
        val number = day.date.toEpochDays()
        val hour = (ts - day.start) / 3600.0
        val even = number % 2 == 0L
        val past = day.end <= midnight()
        fun within(from: Double, to: Double) = hour >= from && hour < to
    }

    /** The sun on the roof (W): a bell from 7:30 to 18:30, a few clouds, some days greyer. */
    fun solar(ts: Long) = solar(Moment(ts))
    private fun solar(m: Moment): Double {
        if (m.hour < 7.5 || m.hour > 18.5) return 0.0
        val bell = sin((m.hour - 7.5) / 11.0 * PI)
        val clouds = 1.0 - 0.18 * max(0.0, sin(m.ts / 1700.0))
        val grey = if (m.past) 0.6 + 0.4 * abs(sin(m.number * 1.7)) else 1.0
        return round(4200 * bell * bell * clouds * grey)
    }

    /** What each measured device draws by itself (W). */
    private fun usual(id: Long, m: Moment): Double = when (id) {
        WATER_HEATER -> if (m.within(11.5, 14.5)) 1800.0 else 0.0
        WASHER -> if (m.even && m.within(10.0, 11.25)) 420 + 380 * max(0.0, sin(m.ts / 500.0)) else 0.0
        TV_PLUG -> if (m.within(19.0, 23.0)) 95.0 else 4.0
        FRIDGE -> if (sin(m.ts / 600.0) > 0.2) 85.0 else 3.0
        TOWEL_RAIL -> if (m.within(6.5, 8.0) || m.within(19.0, 20.0)) 600.0 else 0.0
        BEDROOM_HEATER -> when {
            m.within(6.0, 7.5) || m.within(20.0, 22.0) -> 750.0
            m.within(0.0, 6.0) -> 180.0
            else -> 0.0
        }
        else -> 0.0
    }

    private class Choice(val since: Long, val power: Double)

    /** What the user changed: the power a device draws since, until the app restarts. */
    private val chosen = mutableMapOf<Long, Choice>()

    fun choose(id: Long, power: Double) {
        chosen[id] = Choice(now(), power)
        latest = null
    }

    /** The home without its measured devices (W): what is always on, the meals. */
    private fun rest(m: Moment): Double {
        var w = 260 + 60 * sin(m.ts / 900.0)
        if (m.within(6.5, 8.5)) w += 600
        if (m.within(12.0, 13.5)) w += 550
        if (m.within(18.5, 21.5)) w += 1100
        return w
    }

    private fun draw(id: Long, m: Moment): Double {
        // From the quarter of an hour the user changed it in, so that the flows of now follow.
        chosen[id]?.takeIf { m.ts + STEP > it.since }?.let { return it.power }
        return if (id == CHARGER) car(m) else usual(id, m)
    }

    private fun Moment.nightCharge() = even && within(22.0, 24.0)
    fun chargesAtNight(ts: Long) = Moment(ts).nightCharge()

    /** The car charges on what the sun leaves, from 6 A, and one night out of two. */
    private fun car(m: Moment): Double {
        if (m.nightCharge()) return NIGHT_CHARGE
        if (!m.within(10.5, 16.5)) return 0.0
        val left = solar(m) - rest(m) - measured.sumOf { draw(it, m) } - 250
        val amps = (left / 230).toInt().coerceAtMost(16)
        return if (amps >= 6) amps * 230.0 else 0.0
    }

    fun power(id: Long, ts: Long = now()) = round(draw(id, Moment(ts)))

    class Point(val ts: Long, val grid: Double, val solar: Double, val battery: Double, val home: Double, val soc: Double, val by: List<Double>)

    private val past = mutableMapOf<LocalDate, List<Point>>()
    /** The curve of today, until the next quarter of an hour. */
    private var latest: List<Point>? = null

    /** The day by quarters of an hour, the battery filled by the sun then emptied by the evening. */
    private fun curve(date: LocalDate): List<Point> {
        past[date]?.let { return it }
        val today = todayDay()
        val over = date < today.date
        if (!over) latest?.takeIf { it.first().ts == today.start && now() < it.last().ts + STEP }?.let { return it }
        val day = if (over) dayOf(date) else today
        val until = if (over) day.end else now() + 1
        var stored = 0.24 * CAPACITY
        val points = (day.start until until step STEP).map { ts ->
            val m = Moment(ts, day)
            val by = consumers.map { draw(it, m) }
            val sun = solar(m)
            val home = round(rest(m) + by.sum())
            val wanted = (sun - home).coerceIn(-BATTERY_MAX, BATTERY_MAX)
            val room = if (wanted > 0) CAPACITY - stored else stored - CAPACITY / 10
            val most = max(0.0, room) * 3600 / STEP
            val battery = round(if (wanted > 0) min(wanted, most) else max(wanted, -most))
            stored += battery * STEP / 3600
            Point(ts, grid = home + battery - sun, solar = sun, battery = battery, home = home, soc = round(stored / CAPACITY * 100), by = by)
        }
        if (over) past[date] = points else latest = points
        return points
    }

    fun flowsNow() = curve(today()).last()

    /** A point of the curve, for the history of the meters. */
    fun flowsAt(ts: Long): Point {
        val points = curve(dayAt(ts).date)
        return points[((ts - points.first().ts) / STEP).toInt().coerceIn(points.indices)]
    }

    private fun kwh(watts: List<Double>) = round(watts.sum() * STEP / 3600) / 1000

    fun energyToday(id: Long): Double = curve(today()).let { points ->
        if (id == INVERTER) kwh(points.map { it.solar }) else kwh(points.map { it.by[consumers.indexOf(id)] })
    }

    private fun consumer(id: Long, devices: List<DeviceView>) =
        devices.firstOrNull { it.id == id }.let { EnergyConsumer(it?.name.orEmpty(), id, it?.roomId) }

    fun live(devices: List<DeviceView>): EnergyLive {
        val p = flowsNow()
        val by = consumers.mapIndexed { i, id -> consumer(id, devices).copy(power = round(p.by[i])) }.sortedByDescending { it.power }
        return EnergyLive(
            roles = EnergyRoles(grid = true, solar = true, battery = true, consumption = true),
            grid = p.grid, solar = p.solar, battery = p.battery, home = p.home,
            consumers = by, other = p.home - by.sumOf { it.power ?: 0.0 },
        )
    }

    private fun totals(day: LocalDate, devices: List<DeviceView>): DayEnergy {
        val points = curve(day)
        val exported = kwh(points.map { max(0.0, -it.grid) })
        val production = kwh(points.map { it.solar })
        val consumption = kwh(points.map { it.home })
        val by = consumers.mapIndexed { i, id -> consumer(id, devices).copy(energy = kwh(points.map { it.by[i] })) }.sortedByDescending { it.energy }
        return DayEnergy(
            day = day.toString(),
            imported = kwh(points.map { max(0.0, it.grid) }), exported = exported, production = production,
            charged = kwh(points.map { max(0.0, it.battery) }), discharged = kwh(points.map { max(0.0, -it.battery) }),
            consumption = consumption, selfConsumed = max(0.0, r1(production - exported)),
            consumers = by, other = max(0.0, r1(consumption - by.sumOf { it.energy ?: 0.0 })),
        )
    }

    fun day(asked: LocalDate?, devices: List<DeviceView>): EnergyDay {
        val day = minOf(asked ?: today(), today())
        return EnergyDay(
            date = day.toString(), bucket = STEP,
            points = curve(day).map { EnergyPoint(it.ts, it.grid, it.solar, it.battery, it.home) },
            totals = totals(day, devices),
        )
    }

    fun lastDays(n: Int, devices: List<DeviceView>) =
        (n.coerceIn(1, DAYS) - 1 downTo 0).map { totals(today().minus(it, DateTimeUnit.DAY), devices) }
}
