package com.breezone.app.data

import com.breezone.app.resources.Res
import com.breezone.app.resources.comfort_name_away
import com.breezone.app.resources.comfort_name_comfort
import com.breezone.app.resources.comfort_name_eco
import com.breezone.app.resources.demo_comfort_rule
import com.breezone.app.resources.demo_comfort_then
import com.breezone.app.resources.demo_comfort_when
import io.ktor.http.HttpMethod
import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.TimeZone
import kotlinx.datetime.atStartOfDayIn
import kotlinx.datetime.plus
import kotlinx.datetime.toLocalDateTime
import kotlinx.serialization.json.JsonPrimitive
import org.jetbrains.compose.resources.getString
import kotlin.time.Clock

/** The comfort profiles of the demonstration: Confort in the morning and the evening, Éco otherwise. */
internal object DemoComfort {
    private var profiles: MutableList<ComfortProfile>? = null
    private var nextId = 4L
    private const val RULE = 9L

    private suspend fun list() = profiles ?: mutableListOf(
        ComfortProfile(1, getString(Res.string.comfort_name_comfort), "#f97316", heat = JsonPrimitive(20), cool = JsonPrimitive(25)),
        ComfortProfile(2, getString(Res.string.comfort_name_eco), "#a78bfa", heat = JsonPrimitive(17), cool = JsonPrimitive(27)),
        ComfortProfile(3, getString(Res.string.comfort_name_away), "#38bdf8", heat = JsonPrimitive(15), cool = JsonPrimitive("off")),
    ).also { profiles = it }

    /** The start of each stretch of a day (minutes), and its profile. */
    private val usual = listOf(0 to 2L, 390 to 1L, 510 to 2L, 1050 to 1L, 1350 to 2L)

    private fun segments(at: (Int) -> Long) = usual.mapIndexed { i, (from, id) ->
        ComfortSegment(at(from), at(usual.getOrNull(i + 1)?.first ?: 1440), ComfortEffect(ComfortEffectMode.Comfort, id), RULE)
    }

    /** The profile asked for, or the one planned now. */
    suspend fun profile(id: Long?): ComfortProfile? {
        val t = Clock.System.now().toLocalDateTime(TimeZone.currentSystemDefault())
        val wanted = id ?: usual.last { it.first <= t.hour * 60 + t.minute }.second
        return list().firstOrNull { it.id == wanted }
    }

    private suspend fun rule() = ChargeRuleRef(RULE, getString(Res.string.demo_comfort_rule))

    private suspend fun shown(p: ComfortProfile) = if (p.id <= 2) p.copy(automations = listOf(rule())) else p

    private suspend fun device(): DeviceComfort {
        val zone = TimeZone.currentSystemDefault()
        val today = Clock.System.now().toLocalDateTime(zone).date
        val days = (0..2).map { n ->
            val day = today.plus(n, DateTimeUnit.DAY)
            val start = day.atStartOfDayIn(zone).epochSeconds
            ComfortDay(day.toString(), segments = segments { start + it * 60L })
        }
        return DeviceComfort(list().map { it.ref }, days = days, automations = listOf(rule()))
    }

    suspend fun handle(path: String, method: HttpMethod, body: suspend () -> String): String? {
        val list = list()
        val id = path.substringAfterLast('/').toLongOrNull()
        suspend fun write(id: Long) = FzJson.decodeFromString(ComfortProfileWrite.serializer(), body())
            .let { ComfortProfile(id, it.name, it.color, it.mode, it.heat, it.cool, it.heater, it.rooms) }
        return when {
            path == "/api/comfort/profiles" && method == HttpMethod.Post -> write(nextId++).also { list += it }.let { FzJson.encodeToString(it) }
            path == "/api/comfort/profiles" -> FzJson.encodeToString(list.map { shown(it) })
            path.startsWith("/api/comfort/profiles/") -> {
                val index = list.indexOfFirst { it.id == id }.takeIf { it >= 0 } ?: return null
                if (method == HttpMethod.Delete) FzJson.encodeToString(list.removeAt(index))
                else write(list[index].id).also { list[index] = it }.let { FzJson.encodeToString(it) }
            }
            path == "/api/comfort/plan" -> {
                val then = getString(Res.string.demo_comfort_then)
                val summary = ChargeRuleSummary(`when` = getString(Res.string.demo_comfort_when), actions = listOf(then))
                FzJson.encodeToString(ComfortPlan(listOf(ComfortWeek((1..7).toList(), segments { it.toLong() })), listOf(ComfortRule(RULE, rule().name, summary = summary, placed = true))))
            }
            path.endsWith("/comfort") -> FzJson.encodeToString(device())
            else -> null
        }
    }
}
