package com.breezone.app.data

import com.breezone.app.resources.*
import io.ktor.http.HttpMethod
import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.plus
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.getString
import kotlin.math.round

/** The charging of the demonstration: on the solar surplus by day, up to the « Nuit » profile at night. */
internal object DemoCharging {
    const val RULE = 8L
    private const val NIGHT = 1L
    private var profiles: MutableList<ChargeProfileView>? = null
    private var nextId = 2L
    private var asked: ChargeNow? = null
    private var takesCurrent = false

    private val night = ChargeEffect(ChargeEffectMode.Profile, NIGHT)
    private val solar = ChargeEffect(ChargeEffectMode.Solar)

    /** The stretches of a day (minutes). */
    private val usual = listOf(ChargeDaySegment(0, 420, night), ChargeDaySegment(420, 1320, solar), ChargeDaySegment(1320, 1440, night))

    private suspend fun list() = profiles ?: mutableListOf(ChargeProfileView(NIGHT, getString(Res.string.demo_charge_night), 7.4, "#6366f1")).also { profiles = it }
    private suspend fun rule() = ChargeRuleRef(RULE, getString(Res.string.demo_automation_car))
    private suspend fun shown(p: ChargeProfileView) = if (p.id == NIGHT) p.copy(automations = listOf(rule())) else p

    private suspend fun view(): ChargingView {
        val now = DemoEnergy.now()
        val minutes = DemoEnergy.hourOf(now) * 60
        val atNight = usual.last { it.start <= minutes }.effect == night
        val watts = DemoEnergy.power(DemoEnergy.CHARGER)
        val days = (0..2).map { n ->
            val day = DemoEnergy.today().plus(n, DateTimeUnit.DAY)
            val start = DemoEnergy.startOf(day)
            ChargeDay(day.toString(), segments = usual.map { ChargeSegment(start + it.start * 60, start + it.end * 60, it.effect, RULE) })
        }
        val (state, reason) = when {
            asked != null -> "now" to Res.string.demo_charge_status_now
            watts > 0 && atNight -> "charging" to Res.string.demo_charge_status_night
            watts > 0 -> "solar" to Res.string.demo_charge_status_solar
            atNight -> "waiting" to Res.string.demo_charge_status_idle
            else -> "waiting" to Res.string.demo_charge_status_waiting
        }
        val next = days.flatMap { it.segments }.firstOrNull { it.start > now && it.effect == night && (it.end - it.start) < 7 * 3600 }
        return ChargingView(
            mode = if (atNight) ChargeMode.Profile else ChargeMode.Solar, profileId = NIGHT.takeIf { atNight }, automation = rule(),
            profiles = list().map { ChargeProfileRef(it.id, it.name, it.kw, it.color) }, takesCurrent = takesCurrent, now = asked,
            status = ChargeStatus(state, getString(reason)),
            next = next?.takeIf { asked == null }?.let { ChargeNext(it.start, it.start + 9 * 3600, night, 7.4, rule()) },
            days = days, automations = listOf(rule()), canControl = true,
        )
    }

    private suspend fun plan(): ChargeRulePlan {
        val charger = DemoDevices.find(DemoEnergy.CHARGER)
        return ChargeRulePlan(
            RULE, rule().name,
            summary = ChargeRuleSummary(
                `when` = listOf(getString(Res.string.demo_automation_car_when), getString(Res.string.demo_automation_car_when2)).joinToString(" · "),
                conditions = listOf(getString(Res.string.demo_automation_car_if)), joined = "et",
                actions = listOf(getString(Res.string.demo_automation_car_then)), otherwise = listOf(getString(Res.string.demo_automation_car_else)),
            ),
            devices = listOf(ChargeRuleRef(DemoEnergy.CHARGER, charger?.name.orEmpty())), placed = true,
            bars = listOf(ChargeBar(DemoEnergy.CHARGER, segments = usual)),
        )
    }

    suspend fun handle(path: String, method: HttpMethod, body: suspend () -> String): String? {
        val list = list()
        val id = path.substringAfterLast('/').toLongOrNull()
        suspend fun write(id: Long) = FzJson.decodeFromString(ChargeProfileWrite.serializer(), body()).let { ChargeProfileView(id, it.name, it.kw, it.color) }
        return when {
            path == "/api/charging/automations" -> FzJson.encodeToString(listOf(plan()))
            path == "/api/charging/profiles" && method == HttpMethod.Post -> FzJson.encodeToString(write(nextId++).also { list += it })
            path == "/api/charging/profiles" -> FzJson.encodeToString(list.map { shown(it) })
            path.startsWith("/api/charging/profiles/") -> {
                val index = list.indexOfFirst { it.id == id }.takeIf { it >= 0 } ?: return null
                FzJson.encodeToString(if (method == HttpMethod.Delete) list.removeAt(index) else write(list[index].id).also { list[index] = it })
            }
            path.endsWith("/charging/now") -> {
                if (method == HttpMethod.Delete) {
                    asked = null
                    DemoDevices.act(DemoEnergy.CHARGER, "ev.charger", "stop", buildJsonObject {})
                } else {
                    val input = FzJson.decodeFromString(ChargeNowInput.serializer(), body())
                    val kw = input.kw ?: 7.4
                    val amps = round(kw * 1000 / 230).toLong()
                    asked = ChargeNow(amps, kw, input.until, input.kwh, input.kwh)
                    DemoDevices.act(DemoEnergy.CHARGER, "ev.charger", "start", buildJsonObject { put("limit", amps) })
                }
                FzJson.encodeToString(view())
            }
            path.endsWith("/charging/current") -> {
                takesCurrent = FzJson.parseToJsonElement(body()).jsonObject["on"]?.jsonPrimitive?.booleanOrNull == true
                FzJson.encodeToString(view())
            }
            path.endsWith("/charging") -> FzJson.encodeToString(view())
            else -> null
        }
    }

    /** The water heater then the car, on what the sun leaves. */
    suspend fun surplus(waterHeaterRule: ChargeRuleRef): SurplusView {
        suspend fun load(id: Long, kind: String, rule: ChargeRuleRef, priority: Int, power: Double?) = SurplusLoad(
            id, DemoDevices.find(id)?.name.orEmpty(), kind, rule.id, rule.name, priority, power,
            status = if (DemoEnergy.power(id) > 0 && !(id == DemoEnergy.CHARGER && DemoEnergy.chargesAtNight(DemoEnergy.now()))) SurplusStatus("solar", getString(Res.string.demo_charge_status_solar_load))
            else SurplusStatus("waiting", getString(Res.string.demo_charge_status_waiting)),
        )
        return SurplusView(
            meter = true, export = -DemoEnergy.flowsNow().grid,
            loads = listOf(load(DemoEnergy.WATER_HEATER, "relay", waterHeaterRule, 1, 1800.0), load(DemoEnergy.CHARGER, "charger", rule(), 2, null)),
        )
    }

    fun shedding() = SheddingView(
        enabled = true, powerKva = 9.0, meter = true, grid = DemoEnergy.flowsNow().grid,
        devices = DemoDevices.all.filter { it.has(TraitIds.CLIMATE_HEATER) }.map { d ->
            val power = DemoEnergy.power(d.id)
            ShedDevice(d.id, d.name, d.roomId, action = "eco", state = if (power > 0) "ready" else "idle", power = power)
        },
    )
}
