package com.breezone.app.data

import kotlinx.serialization.Transient
import kotlin.concurrent.Volatile
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject

/** A device of a server (`/api/devices`): an Airzone zone or a device of a module. */
@Serializable
data class DeviceView(
    val id: Long,
    val kind: String = "",
    val traits: List<String> = emptyList(),
    val source: String = "",
    val sourceId: Long? = null,
    val installationId: Long? = null,
    /** The other Breezone server that shares it (`node.id` of its installations). */
    val nodeId: Long? = null,
    val reference: JsonElement = JsonNull,
    val name: String = "",
    val roomId: Long? = null,
    /** For an energy measure: "grid" | "grid_backup" | "solar" | "battery" | "consumption". */
    val role: String? = null,
    val position: Long = 0,
    val available: Boolean = true,
    val state: JsonObject? = null,
    /** This user may drive it (absent before server 0.11: the server then decides). */
    val canControl: Boolean? = null,
    /** Plugs: what is plugged in ("light" also shows it with the lights). */
    val usage: String? = null,
    /** Plugs: left on by « all off », the scenes and the automations. */
    val keepOn: Boolean = false,
    /** Plugs: minutes on before it is switched off. */
    val autoOff: Long? = null,
    val favorite: Boolean = false,
    /** Openings: left out of the group commands (« open all the… », groups of the automations). */
    val apart: Boolean = false,
) {
    fun has(traitId: String) = traitId in traits

    /** Whether it has the trait, whatever its version (for what is shown, not for its state). */
    fun hasTrait(name: String) = traits.any { it.substringBefore('@') == name }

    /** A plug said to feed a lamp: shown with the lights too. */
    val isLampPlug get() = usage == "light" && has(TraitIds.SWITCH_RELAY) && !has(TraitIds.LIGHT)

    /** Its controls are enabled: it answers, and this user may drive it. */
    val usable get() = available && canControl != false

    /** The states already decoded, by serializer: the cards ask for them at each composition. */
    @Transient
    @Volatile
    private var decoded: Map<KSerializer<*>, Any?> = emptyMap()

    /** The state as a trait describes it (its defaults when unknown). */
    @Suppress("UNCHECKED_CAST")
    fun <T> stateAs(serializer: KSerializer<T>): T? {
        val state = state ?: return null
        val known = decoded
        if (serializer in known) return known[serializer] as T?
        return runCatching { FzJson.decodeFromJsonElement(serializer, state) }.getOrNull().also { decoded = known + (serializer to it) }
    }
}

@Serializable
data class Room(
    val id: Long,
    val name: String,
    val position: Long = 0,
)

/** A scene of a module's own app (Hue). */
@Serializable
data class SceneView(
    val sourceId: Long,
    val id: String,
    val name: String,
    val room: String? = null,
    val deviceIds: List<Long> = emptyList(),
)

@Serializable
data class DeviceActionInput(
    val trait: String,
    val action: String,
    val params: JsonObject,
)

/** A folder of the albums a module offers, read only (`GET /api/media/folder`). */
@Serializable
data class MediaFolder(
    val configured: Boolean = false,
    val path: String = "",
    val folders: List<String> = emptyList(),
    val tracks: List<MediaTrack> = emptyList(),
    val truncated: Boolean = false,
    /** Why the folder set cannot be shown (missing, not readable). */
    val problem: String? = null,
    /** The signed path of the cover of the album: a picture of the folder (cover.jpg…). */
    val cover: String? = null,
)

/**
 * A song of the folder; no [url] while Breezone's address on the local network is unknown. [artist]
 * and [art] go with a song of a catalogue (or the cover of its folder) to the deck that plays it.
 */
@Serializable
data class MediaTrack(val name: String, val title: String, val url: String? = null, val artist: String? = null, val art: String? = null)

/** An item of the music of a service (Plex…, `GET /api/devices/{id}/browse`). */
@Serializable
data class CatalogItem(
    /** "folder", "playlist", "album", "artist" or "track". */
    val kind: String,
    val title: String,
    val subtitle: String? = null,
    val artist: String? = null,
    /** Where its content is read. */
    val path: String? = null,
    val art: String? = null,
    /** A file a deck plays itself. */
    val url: String? = null,
    /** What only the service plays, on a speaker of its own. */
    val uri: String? = null,
    val count: Int? = null,
    val duration: Int? = null,
) {
    val isTrack get() = kind == "track"
}

/** A page of the music of a service; [more] the path of the next one. */
@Serializable
data class CatalogPage(val title: String = "", val items: List<CatalogItem> = emptyList(), val more: String? = null)

/** What a server's modules provide (lights, shutters, ventilation…), read on demand. */
data class ServerDevices(
    val devices: List<DeviceView> = emptyList(),
    val rooms: List<Room> = emptyList(),
    val scenes: List<SceneView> = emptyList(),
    /** The pages the modules add to the bar. */
    val pages: List<UiPage> = emptyList(),
    val loaded: Boolean = false,
    /** No grid measure, Linky stands for it: the energy page exists without a live figure. */
    val linkyGrid: Boolean = false,
    /** The plan of the home, once it is drawn: this server's, shown with its own installations. */
    val home: HomePlanView? = null,
) {
    /** The devices of modules (not the Airzone zones, shown by the climate screens). */
    val modules: List<DeviceView> = devices.filter { it.sourceId != null }
    fun withTrait(traitId: String) = modules.filter { it.has(traitId) }

    /** The lights, and the plugs said to feed a lamp. */
    fun lights() = modules.filter { it.has(TraitIds.LIGHT) || it.isLampPlug }

    /**
     * What goes with an installation (see [goesWith]): the scenes that set its devices, the rooms
     * holding them, the pages of the modules with this server's.
     */
    fun of(installation: Installation?, all: List<Installation>): ServerDevices {
        if (installation == null) return this
        val own = ownModulesGoWith(installation, all)
        val kept = devices.filter { it.goesWith(installation, all) }
        val ids = kept.mapTo(HashSet()) { it.id }
        val roomIds = kept.mapNotNullTo(HashSet()) { it.roomId }
        // A room another server's devices were put in (« Node · Room ») goes with that server's installation.
        val filled = devices.mapNotNullTo(HashSet()) { it.roomId }
        return copy(
            devices = kept,
            rooms = rooms.filter { it.id in roomIds || (own && it.id !in filled) },
            scenes = scenes.filter { s -> if (s.deviceIds.isEmpty()) own else s.deviceIds.any { it in ids } },
            pages = if (own) pages else emptyList(),
            home = home.takeIf { own },
        )
    }
}

/**
 * What a screen of an installation shows of a server's devices: only what goes with it, and nothing
 * while it is not known yet ([installationId] null: everything of the server).
 */
fun List<ServerState>.devicesOf(all: Map<String, ServerDevices>, serverId: String, installationId: Long?): ServerDevices {
    val server = firstOrNull { it.account.id == serverId }
    val data = all[serverId] ?: ServerDevices()
    if (installationId == null) return data
    val installation = server?.installations?.firstOrNull { it.id == installationId } ?: return ServerDevices()
    return data.of(installation, server.installations)
}

/**
 * Whether a device goes with an installation: a zone with its own; a device another Breezone server
 * shares with that server's installations; a device of this server's modules with its own
 * installations (with every one when it has none). A device of a server none of whose
 * installations is here goes with this server's.
 */
fun DeviceView.goesWith(installation: Installation?, all: List<Installation>): Boolean = when {
    installation == null -> true
    installationId != null -> installationId == installation.id
    nodeId != null && all.any { it.node?.id == nodeId } -> installation.node?.id == nodeId
    else -> ownModulesGoWith(installation, all)
}

/** This server's modules (and its energy) go with its own installations, with every one when it has none. */
fun ownModulesGoWith(installation: Installation?, all: List<Installation>) =
    installation == null || installation.access != "node" || all.none { it.access == "local" }

enum class ChargerShown { Available, Plugged, Charging, Paused, Fault }

/** Paused only matters with a car plugged in, and a paused charger may still say "charging" at 0 W. */
val EvChargerState.shown: ChargerShown
    get() {
        val plugged = vehicle == true || status == EvChargerStatus.Plugged || status == EvChargerStatus.Charging
        return when {
            status == EvChargerStatus.Fault -> ChargerShown.Fault
            paused && plugged -> ChargerShown.Paused
            status == EvChargerStatus.Charging -> ChargerShown.Charging
            status == EvChargerStatus.Plugged -> ChargerShown.Plugged
            status == null -> ChargerShown.Fault
            else -> ChargerShown.Available
        }
    }

/** The curves a device forecasts (`/api/devices/{id}/forecast`): `[ts, value]` points by name. */
@Serializable
data class DeviceForecast(val series: Map<String, List<List<Double>>> = emptyMap())

/** The history of a device (`/api/devices/{id}/history`): `[ts, value]` points by field. */
@Serializable
data class DeviceHistory(
    val bucket: Long = 0,
    val series: Map<String, List<List<Double>>> = emptyMap(),
    /** The oldest point of the device (seconds): the periods offered stop there. */
    val oldest: Long? = null,
    /** The modes of an electric heater over the period; the times without a reading are left out. */
    val modes: List<ModePeriod> = emptyList(),
)

/** A period a heater stayed in a mode (seconds). */
@Serializable
data class ModePeriod(val since: Long, val until: Long, val mode: String)

/** A stretch of a band from 0 to 1; `mode` is null when it is unknown. */
data class ModeSpan(val mode: String?, val start: Float, val end: Float)

/** The periods placed on a band from [from] to [until], the gaps included; what is outside is cut. */
fun modeSpans(periods: List<ModePeriod>, from: Long, until: Long): List<ModeSpan> {
    val length = (until - from).toFloat()
    if (length <= 0) return emptyList()
    val out = mutableListOf<ModeSpan>()
    var at = from
    for (p in periods) {
        val since = maxOf(p.since, at)
        val end = minOf(p.until, until)
        if (end <= since) continue
        if (since > at) out += ModeSpan(null, (at - from) / length, (since - from) / length)
        out += ModeSpan(p.mode, (since - from) / length, (end - from) / length)
        at = end
    }
    if (out.isNotEmpty() && at < until) out += ModeSpan(null, (at - from) / length, 1f)
    return out
}

/** Which roles the home has a measure of (`/api/energy/live`). */
@Serializable
data class EnergyRoles(
    val grid: Boolean = false,
    val solar: Boolean = false,
    val battery: Boolean = false,
    val consumption: Boolean = false,
) {
    val any get() = grid || solar || battery || consumption
}

/** What a consumption measure measures, with its power now (W) or energy (kWh). */
@Serializable
data class EnergyConsumer(
    val name: String,
    val deviceId: Long? = null,
    val roomId: Long? = null,
    val power: Double? = null,
    val energy: Double? = null,
    /** When its power was measured, when that is not now (a meter of the cloud, told late). */
    val measuredAt: Long? = null,
)

/** The home now (W): grid drawn (negative: returned), solar, battery charging (negative: discharging), home. */
@Serializable
data class EnergyLive(
    val roles: EnergyRoles = EnergyRoles(),
    /** "grid": Linky stands for the grid (no live figure); "grid_backup": it fills the gaps. */
    val linky: String? = null,
    val grid: Double? = null,
    val solar: Double? = null,
    val battery: Double? = null,
    val home: Double? = null,
    val consumers: List<EnergyConsumer> = emptyList(),
    val other: Double? = null,
)

@Serializable
data class EnergyPoint(
    val ts: Long,
    val grid: Double? = null,
    val solar: Double? = null,
    val battery: Double? = null,
    val home: Double? = null,
)

/** Energy of the home over a day (kWh); null for what it has no measure of. */
@Serializable
data class DayEnergy(
    val day: String = "",
    val imported: Double? = null,
    val exported: Double? = null,
    val production: Double? = null,
    val charged: Double? = null,
    val discharged: Double? = null,
    val consumption: Double? = null,
    val selfConsumed: Double? = null,
    val consumers: List<EnergyConsumer> = emptyList(),
    val other: Double? = null,
)

@Serializable
data class EnergyDay(
    val date: String = "",
    val bucket: Long = 900,
    val points: List<EnergyPoint> = emptyList(),
    val totals: DayEnergy = DayEnergy(),
)

@Serializable
data class EnergyRange(val firstDay: String? = null)

/** The oldest point of a history (seconds): the periods offered stop there. */
@Serializable
data class HistoryRange(val oldest: Long? = null)

/** Periods of a curve over time, in hours; a longer one only when the history goes back further. */
object Periods {
    const val DAY = 24
    const val WEEK = 24 * 7
    const val MONTH = 24 * 30
    const val YEAR = 24 * 365
    const val FIVE_YEARS = 24 * 365 * 5
    val ALL = listOf(DAY, WEEK, MONTH, YEAR, FIVE_YEARS)

    fun available(oldest: Long?, now: Long, all: List<Int> = ALL): List<Int> {
        val age = if (oldest == null) 0L else now - oldest
        return all.filterIndexed { i, _ -> i == 0 || age > all[i - 1] * 3600L }
    }

    /** Seconds per point: about one every 15 min on a day, one a month over five years. */
    fun bucket(hours: Int): Int = when {
        hours <= DAY -> 900
        hours <= WEEK -> 3600
        hours <= MONTH -> 4 * 3600
        hours <= YEAR -> 86_400
        else -> 30 * 86_400
    }
}

/** The colour of a Tempo day. */
@Serializable
enum class DayColor {
    @SerialName("blue") Blue,
    @SerialName("white") White,
    @SerialName("red") Red,
}

/** The price of the kWh now: its slot (peak, off-peak…) and its profile (blue day…). */
@Serializable
data class PriceAt(
    val price: Double,
    val slot: String = "",
    val profile: String = "",
    val profileName: String = "",
)

/** A stretch of time at one price. */
@Serializable
data class PricePeriod(
    val start: Long,
    val end: Long,
    val price: Double,
    val slot: String = "",
    val profileName: String = "",
)

@Serializable
data class TempoView(val today: DayColor? = null, val tomorrow: DayColor? = null)

/** The price of electricity (`/api/installations/{id}/electricity/price`): null without a tariff. */
@Serializable
data class PriceView(
    val currency: String = "EUR",
    val now: PriceAt? = null,
    val periods: List<PricePeriod> = emptyList(),
    val tempo: TempoView? = null,
)

/** An hour of the forecast (`/api/weather`). */
@Serializable
data class WeatherHour(
    val ts: Long,
    val temperature: Double? = null,
    /** WMO weather code. */
    val code: Long? = null,
    val precipitationProbability: Double? = null,
)

@Serializable
data class WeatherReport(
    val place: String = "",
    val temperature: Double? = null,
    val apparent: Double? = null,
    val code: Long? = null,
    val wind: Double? = null,
    val todayMin: Double? = null,
    val todayMax: Double? = null,
    val hours: List<WeatherHour> = emptyList(),
    /** Who the forecast comes from, credited under it. */
    val credit: String? = null,
)

/** The sun of today, and where it is now, in degrees; [azimuth]: from the north, clockwise. */
@Serializable
data class SunTimes(val sunrise: Long? = null, val sunset: Long? = null, val elevation: Double? = null, val azimuth: Double? = null)

/** The weather of the home (null without a city) and the sun of today. */
@Serializable
data class WeatherView(val weather: WeatherReport? = null, val sun: SunTimes? = null)
