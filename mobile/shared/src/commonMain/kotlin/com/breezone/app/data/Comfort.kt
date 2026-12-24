package com.breezone.app.data

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonPrimitive

/** Follow a comfort profile; no `profileId`: the one planned at this hour; no `roomId`: the whole home. */
@Serializable
data class ComfortCommand(val profileId: Long? = null, val roomId: Long? = null)

/** What a room has instead of the rest of the home (a missing setting: as the profile). */
@Serializable
data class ComfortRoom(
    val roomId: Long,
    /** The profile changes nothing there. */
    val leave: Boolean = false,
    val heat: JsonPrimitive? = null,
    val cool: JsonPrimitive? = null,
    val heater: String? = null,
)

/** A comfort profile as it is written. A level is a temperature, "off", or null (left as it is). */
@Serializable
data class ComfortProfileWrite(
    val name: String,
    val color: String? = null,
    /** "heat" | "cool" */
    val mode: String? = null,
    val heat: JsonPrimitive? = null,
    val cool: JsonPrimitive? = null,
    /** The mode of the pilot-wire heaters. */
    val heater: String? = null,
    val rooms: List<ComfortRoom> = emptyList(),
) {
    /** The server refuses a profile that sets nothing. */
    val setsSomething
        get() = mode != null || heat != null || cool != null || heater != null || rooms.any { it.heat != null || it.cool != null || it.heater != null }
}

/** `GET /api/comfort/profiles`, with what applies it. */
@Serializable
data class ComfortProfile(
    val id: Long,
    val name: String,
    val color: String? = null,
    val mode: String? = null,
    val heat: JsonPrimitive? = null,
    val cool: JsonPrimitive? = null,
    val heater: String? = null,
    val rooms: List<ComfortRoom> = emptyList(),
    val automations: List<ChargeRuleRef> = emptyList(),
    val scenes: List<ChargeRuleRef> = emptyList(),
) {
    val write get() = ComfortProfileWrite(name, color, mode, heat, cool, heater, rooms)
    val ref get() = ComfortProfileRef(id, name, color)
}

@Serializable
data class ComfortProfileRef(val id: Long, val name: String, val color: String? = null)

@Serializable
enum class ComfortEffectMode {
    @SerialName("comfort") Comfort,
    @SerialName("set") Set,
}

/** What the automations tell the climate: a profile, or a setting without one (`to`: a mode). */
@Serializable
data class ComfortEffect(
    val mode: ComfortEffectMode,
    val profileId: Long? = null,
    val on: Boolean? = null,
    val setpoint: Double? = null,
    val to: String? = null,
) {
    val isOff get() = mode == ComfortEffectMode.Set && (on == false || to == "off" || to == "stop")
}

@Serializable
data class ComfortSegment(val start: Long, val end: Long, val effect: ComfortEffect? = null, val automationId: Long? = null)

@Serializable
data class ComfortDay(val day: String, val color: DayColor? = null, val segments: List<ComfortSegment> = emptyList())

/** What the automations plan for a zone or a heater (`GET /api/devices/{id}/comfort`). */
@Serializable
data class DeviceComfort(
    val profiles: List<ComfortProfileRef> = emptyList(),
    /** A heater on its own schedule: the profiles leave it to it. */
    val ownSchedule: Boolean = false,
    val days: List<ComfortDay> = emptyList(),
    val automations: List<ChargeRuleRef> = emptyList(),
) {
    fun at(ts: Long): ComfortSegment? = days.firstOrNull()?.segments?.firstOrNull { ts >= it.start && ts < it.end && it.effect != null }
}

/** Days that go alike (1 Monday … 7 Sunday), in minutes from midnight. */
@Serializable
data class ComfortWeek(val days: List<Int>, val segments: List<ComfortSegment> = emptyList())

@Serializable
data class ComfortRule(
    val id: Long,
    val name: String,
    val enabled: Boolean = true,
    val summary: ChargeRuleSummary = ChargeRuleSummary(),
    /** One of its triggers is at a time: it shows on the friezes. */
    val placed: Boolean = false,
)

/** What the automations plan for the whole home over a week (`GET /api/comfort/plan`). */
@Serializable
data class ComfortPlan(val week: List<ComfortWeek> = emptyList(), val automations: List<ComfortRule> = emptyList())

/** The settings of a profile worth showing in a home. */
data class ComfortColumns(val zones: Boolean, val cools: Boolean, val heaters: Boolean)

/** The devices of this server's own home that a profile may set. */
fun comfortDevices(devices: List<DeviceView>, installations: List<Installation>): List<DeviceView> {
    val nodes = installations.filter { it.access == "node" }.map { it.id }.toSet()
    return devices.filter { d -> d.installationId !in nodes && (d.has(TraitIds.CLIMATE_ZONE) || d.has(TraitIds.CLIMATE_HEATER)) }
}

fun comfortColumns(devices: List<DeviceView>, installations: List<Installation>): ComfortColumns {
    val zones = devices.filter { it.has(TraitIds.CLIMATE_ZONE) }
    val cools = zones.any { d ->
        val inst = installations.firstOrNull { it.id == d.installationId }?.takeIf { d.source == "airzone" }
        if (inst != null) return@any inst.zones.any { z -> Mode.Cooling in z.modes || Mode.Auto in z.modes }
        val s = d.state ?: return@any false
        val modes = (s["modes"] as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.contentOrNull }
        val mode = (s["mode"] as? JsonPrimitive)?.contentOrNull
        mode == "cooling" || mode == "auto" || "cooling" in modes || s["cool_setpoint"]?.jsonPrimitive?.contentOrNull != null
    }
    return ComfortColumns(zones.isNotEmpty(), cools, devices.any { it.has(TraitIds.CLIMATE_HEATER) })
}
