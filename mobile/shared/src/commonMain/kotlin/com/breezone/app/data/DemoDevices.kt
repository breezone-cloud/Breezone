package com.breezone.app.data

import com.breezone.app.resources.*
import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.DayOfWeek
import kotlinx.datetime.plus
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.getString
import kotlin.math.PI
import kotlin.math.max
import kotlin.math.round
import kotlin.math.sin
import kotlin.time.Instant

private fun json(v: Any?): JsonElement = when (v) {
    null -> JsonNull
    is JsonElement -> v
    is Boolean -> JsonPrimitive(v)
    is Number -> JsonPrimitive(v)
    is List<*> -> JsonArray(v.map(::json))
    else -> JsonPrimitive(v.toString())
}

private fun state(vararg pairs: Pair<String, Any?>) = JsonObject(pairs.associate { (k, v) -> k to json(v) })

/** The rooms of the demonstration and one device of each kind, with what the user does to them. */
internal object DemoDevices {
    const val LIVING = 1L
    const val OFFICE = 2L
    const val BEDROOM = 3L
    const val KITCHEN = 4L
    const val BATHROOM = 5L
    const val GARAGE = 6L
    const val BEDROOM2 = 7L
    const val DRESSING = 8L
    const val HALL = 9L
    const val GARDEN = 10L

    const val DOORBELL = 166L
    const val FORECAST = 129L
    private const val BINS = 185L
    private const val FIRST_PANEL = 191L
    private const val PANELS = 10
    private const val INVERTER_SERIAL = "1121A0"

    private class Song(val title: String, val secs: Long, val art: String)

    private var songs: List<Song> = emptyList()
    private var album = ""
    private var binsNext = ""
    private var favorites: List<String> = emptyList()
    private var playedAt = DemoEnergy.now()

    private val devices = LinkedHashMap<Long, DeviceView>()
    var rooms: List<Room> = emptyList()
        private set

    val all get() = devices.values.toList()
    fun find(id: Long?) = devices[id]

    /** Builds the home on first use, in the phone's language. */
    suspend fun ensure() {
        if (devices.isNotEmpty()) return
        rooms = listOf(
            LIVING to Res.string.demo_zone_living, KITCHEN to Res.string.demo_room_kitchen, HALL to Res.string.demo_room_hall,
            OFFICE to Res.string.demo_zone_office, BEDROOM to Res.string.demo_zone_bedroom1, BEDROOM2 to Res.string.demo_zone_bedroom2,
            BATHROOM to Res.string.demo_room_bathroom, DRESSING to Res.string.demo_zone_dressing,
            GARAGE to Res.string.demo_room_garage, GARDEN to Res.string.demo_room_garden,
        ).mapIndexed { i, (id, name) -> Room(id, getString(name), i.toLong()) }
        album = getString(Res.string.demo_album)
        binsNext = getString(Res.string.demo_bins_next)
        favorites = listOf(getString(Res.string.demo_favorite_morning), "Jazz", getString(Res.string.demo_routine_evening))
        songs = listOf(Res.string.demo_song_1 to 214L, Res.string.demo_song_2 to 187L, Res.string.demo_song_3 to 243L, Res.string.demo_song_4 to 198L)
            .mapIndexed { i, (title, secs) -> Song(getString(title), secs, Res.getUri("files/demo/cover-${i + 1}.jpg")) }
        for (d in build()) devices[d.id] = d
    }

    private fun song(track: Int) = songs[track - 1].let {
        state("track" to track, "title" to it.title, "artist" to "Les Hautes Terres", "album" to album, "art" to it.art, "track_position" to 0, "track_duration" to it.secs)
    }

    private fun player(playing: Boolean, volume: Int, track: Int) = JsonObject(
        song(track) + state(
            "playing" to playing, "volume" to volume, "source" to "music", "favorites" to favorites,
            "favorite_arts" to listOf(songs[2].art, songs[0].art, songs[3].art), "shuffle" to false, "repeat" to "all",
            "bass" to 0, "treble" to 0, "loudness" to false, "queue" to songs.map { it.title }, "track_position" to 41,
        ),
    )

    private suspend fun build(): List<DeviceView> = buildList {
        val sources = mutableMapOf<String, Long>()
        fun add(id: Long, kind: String, traits: List<String>, source: String, name: String, room: Long?, s: JsonObject = state(), role: String? = null, change: DeviceView.() -> DeviceView = { this }) {
            add(
                DeviceView(
                    id = id, kind = kind, traits = traits, source = source, sourceId = sources.getOrPut(source) { sources.size + 1L },
                    reference = JsonPrimitive("demo-$id"), name = name, roomId = room, role = role, position = id, state = s, canControl = true,
                ).change(),
            )
        }
        // The zones of the installation, as the server lists them with the devices.
        for ((zone, room) in listOf(1L to LIVING, 2L to OFFICE, 3L to BEDROOM, 4L to BEDROOM2, 5L to DRESSING)) add(
            DeviceView(
                id = 140 + zone, installationId = 1, kind = "climate", traits = listOf(TraitIds.CLIMATE_ZONE), source = "airzone",
                reference = buildJsonObject { put("system_id", 1); put("zone_id", zone) },
                name = rooms.first { it.id == room }.name, roomId = room, position = 140 + zone, canControl = true,
            ),
        )

        fun light(id: Long, source: String, name: String, room: Long, on: Boolean, brightness: Int, temp: Int, color: String? = null) = add(
            id, "light", listOf(TraitIds.LIGHT), source, name, room,
            JsonObject(
                state(
                    "on" to on, "brightness" to brightness, "mode" to if (color != null) "color" else "white",
                    "color_temp" to temp, "color_temp_min" to 2000, "color_temp_max" to 6500, "reachable" to true,
                ) + (color?.let { state("color" to it) } ?: state()),
            ),
        )
        val lamp = getString(Res.string.demo_light_living)
        val strip = getString(Res.string.demo_light_strip)
        val pendant = getString(Res.string.demo_light_kitchen)
        light(101, "hue", lamp, LIVING, true, 70, 2700, "#ffb35c")
        light(105, "hue", strip, LIVING, true, 45, 2700, "#5d68ff")
        light(102, "hue", pendant, KITCHEN, true, 85, 3000)
        light(103, "hue", getString(Res.string.demo_light_bedside), BEDROOM, false, 40, 2400)
        light(104, "hue", getString(Res.string.demo_light_office), OFFICE, true, 100, 4500)
        light(106, "zigbee2mqtt", getString(Res.string.demo_light_garden), GARDEN, false, 60, 2700)

        fun cover(id: Long, kind: String, name: String, room: Long, position: Int, apart: Boolean = false) = add(
            id, kind, listOf(TraitIds.COVER_POSITION), "homekit", name, room,
            state("position" to position, "target" to position, "moving" to "stopped", "stoppable" to true),
        ) { copy(apart = apart) }
        cover(111, "shutter", getString(Res.string.demo_cover_living), LIVING, 100)
        cover(112, "shutter", getString(Res.string.demo_cover_kitchen), KITCHEN, 60)
        cover(113, "shutter", getString(Res.string.demo_cover_bedroom), BEDROOM, 0)
        cover(114, "shutter", getString(Res.string.demo_cover_office), OFFICE, 100)
        cover(115, "garage", getString(Res.string.demo_garage_door), GARAGE, 0, apart = true)

        add(DemoEnergy.GRID, "energy.power", listOf(TraitIds.ENERGY_POWER, TraitIds.ENERGY_METER), "shelly", getString(Res.string.demo_meter_grid), GARAGE, role = "grid")
        add(DemoEnergy.WATER_HEATER, "switch.relay", listOf(TraitIds.SWITCH_RELAY, TraitIds.ENERGY_POWER), "shelly", getString(Res.string.demo_water_heater), GARAGE, role = "consumption") { copy(usage = "heater") }
        add(
            DemoEnergy.CHARGER, "ev.charger", listOf(TraitIds.EV_CHARGER, TraitIds.ENERGY_POWER), "trydan", getString(Res.string.demo_charger), GARAGE,
            state("paused" to false, "locked" to false, "limit" to 16, "limit_min" to 6, "limit_max" to 32, "phases" to 1, "auto_limit" to true),
        )
        add(DemoEnergy.INVERTER, "solar.inverter", listOf(TraitIds.SOLAR_INVERTER, TraitIds.ENERGY_POWER), "hoymiles", getString(Res.string.demo_inverter), GARAGE, role = "solar") {
            copy(reference = JsonPrimitive("inv:$INVERTER_SERIAL"))
        }
        add(DemoEnergy.BATTERY, "energy.battery", listOf(TraitIds.ENERGY_POWER, TraitIds.ENERGY_BATTERY), "hoymiles", getString(Res.string.demo_battery), GARAGE, role = "battery")
        for (n in 1..PANELS) add(FIRST_PANEL - 1 + n, "solar.panel", listOf(TraitIds.SOLAR_PANEL), "hoymiles", getString(Res.string.demo_panel, n), null) {
            copy(reference = JsonPrimitive("pv:$INVERTER_SERIAL:$n"))
        }
        add(FORECAST, "solar.forecast", listOf(TraitIds.SOLAR_FORECAST), "forecast_solar", getString(Res.string.demo_forecast), null)

        fun plug(id: Long, name: String, room: Long, usage: String, keepOn: Boolean = false) =
            add(id, "switch.relay", listOf(TraitIds.SWITCH_RELAY, TraitIds.ENERGY_POWER), "zigbee2mqtt", name, room, state("on" to true), "consumption") { copy(usage = usage, keepOn = keepOn) }
        plug(DemoEnergy.WASHER, getString(Res.string.demo_washer), GARAGE, "appliance")
        plug(DemoEnergy.TV_PLUG, getString(Res.string.demo_tv_plug), LIVING, "media")
        plug(DemoEnergy.FRIDGE, getString(Res.string.demo_fridge), KITCHEN, "fridge", keepOn = true)

        for ((id, name, room) in listOf(
            Triple(DemoEnergy.TOWEL_RAIL, Res.string.demo_towel_rail, BATHROOM),
            Triple(DemoEnergy.BEDROOM_HEATER, Res.string.demo_bedroom2_heater, BEDROOM2),
        )) add(
            id, "climate.heater", listOf(TraitIds.CLIMATE_HEATER, TraitIds.ENERGY_POWER), "heatzy", getString(name), room,
            state("mode" to "eco", "modes" to listOf("comfort", "eco", "frost", "off")), "consumption",
        )

        add(
            131, "ventilation.unit", listOf(TraitIds.VENTILATION_UNIT), "renson", getString(Res.string.demo_ventilation), null,
            state("flow" to 118, "power" to 17, "air_quality_index" to 38, "main_pollutant" to "humidity", "worst_room" to getString(Res.string.demo_room_bathroom), "boost" to false, "sensors" to true),
        )
        fun valve(id: Long, room: Long, s: JsonObject) = add(id, "ventilation.room", listOf(TraitIds.VENTILATION_ROOM), "renson", rooms.first { it.id == room }.name, room, s)
        valve(132, BATHROOM, state("flow" to 52, "nominal" to 75, "level" to 70, "profile" to "health", "boost" to false, "humidity" to 68, "temperature" to 21.4, "air_quality_index" to 38, "main_pollutant" to "humidity"))
        valve(133, KITCHEN, state("flow" to 41, "nominal" to 75, "level" to 55, "profile" to "health", "boost" to false, "humidity" to 51, "temperature" to 20.8, "co2" to 720, "voc" to 180, "air_quality_index" to 22))
        valve(134, BEDROOM, state("flow" to 25, "nominal" to 50, "level" to 50, "profile" to "eco", "boost" to false, "humidity" to 47, "temperature" to 18.6, "co2" to 610, "air_quality_index" to 18))

        add(151, "remote", listOf(TraitIds.BUTTON), "hue", getString(Res.string.demo_remote), LIVING, state("buttons" to 4))
        add(
            161, "tv", listOf(TraitIds.MEDIA_TV), "androidtv", getString(Res.string.demo_tv), LIVING,
            state(
                "on" to true, "volume" to 22, "muted" to false, "app" to "Arte", "apps" to listOf("Netflix", "YouTube", "Arte", "Plex"),
                "input" to "HDMI 1", "inputs" to listOf("HDMI 1", "HDMI 2"), "playing" to true, "title" to getString(Res.string.demo_tv_title), "model" to "Google TV",
            ),
        )
        val speakers = listOf(getString(Res.string.demo_speaker_living), getString(Res.string.demo_speaker_kitchen))
        val speaker = state("muted" to false, "group" to null, "grouped" to false, "speakers" to emptyList<String>(), "model" to "Sonos One")
        add(162, "speaker", listOf(TraitIds.MEDIA_PLAYER), "sonos", speakers[0], LIVING, JsonObject(player(true, 24, 2) + speaker))
        add(163, "speaker", listOf(TraitIds.MEDIA_PLAYER), "sonos", speakers[1], KITCHEN, JsonObject(player(false, 18, 1) + speaker))
        add(
            164, "vacuum", listOf(TraitIds.VACUUM), "roborock", getString(Res.string.demo_vacuum), LIVING,
            state("status" to "docked", "battery" to 100, "fan_speed" to "balanced", "fan_speeds" to listOf("quiet", "balanced", "turbo", "max"), "area" to 48, "duration" to 52),
        )
        add(165, "lock", listOf(TraitIds.LOCK), "nuki", getString(Res.string.demo_lock), HALL, state("locked" to true, "status" to "locked", "openable" to true, "battery" to 82))
        add(DOORBELL, "doorbell", listOf(TraitIds.CAMERA, TraitIds.BUTTON), "reolink", getString(Res.string.demo_doorbell), HALL, state("online" to true, "motion" to false, "last_event" to "person", "buttons" to 1))
        add(167, "camera", listOf(TraitIds.CAMERA), "reolink", getString(Res.string.demo_camera), GARDEN, state("online" to true, "motion" to false, "last_event" to "animal"))

        fun sensor(id: Long, trait: String, name: String, room: Long, s: JsonObject) = add(id, "sensor", listOf(trait), "zigbee2mqtt", name, room, s)
        sensor(174, TraitIds.SENSOR_CONTACT, getString(Res.string.demo_window), KITCHEN, state("open" to false, "battery" to 91))
        sensor(175, TraitIds.SENSOR_MOTION, getString(Res.string.demo_motion), HALL, state("motion" to false, "battery" to 76))
        sensor(176, TraitIds.SENSOR_LEAK, getString(Res.string.demo_leak), KITCHEN, state("leak" to false, "battery" to 88))
        sensor(177, TraitIds.SENSOR_SMOKE, getString(Res.string.demo_smoke), HALL, state("smoke" to false, "battery" to 95))
        sensor(178, TraitIds.ENVIRONMENT_SENSOR, getString(Res.string.demo_sensor_bedroom2), BEDROOM2, state("temperature" to 17.1, "humidity" to 52, "battery" to 84))
        sensor(179, TraitIds.ENVIRONMENT_SENSOR, getString(Res.string.demo_sensor_office), OFFICE, state("temperature" to 19.2, "humidity" to 46, "co2" to 780))
        sensor(180, TraitIds.ENVIRONMENT_SENSOR, getString(Res.string.demo_sensor_bathroom), BATHROOM, state("temperature" to 21.4, "humidity" to 68, "battery" to 90))
        add(BINS, "calendar.agenda", listOf(TraitIds.CALENDAR_AGENDA), "waste", getString(Res.string.demo_bins), null)

        val lights = listOf(lamp, strip, pendant)
        fun deck(id: Long, name: String, reference: String, s: JsonObject, room: Long?) = add(
            id, "audio.deck", listOf(TraitIds.AUDIO_DECK), "ambiance", name, null,
            JsonObject(
                s + state(
                    "rooms" to listOfNotNull(room?.toString()), "speakers" to speakers, "zone_speakers" to if (room != null) speakers.take(1) else emptyList(),
                    "deck_lights" to if (room != null) lights.take(2) else emptyList(), "lights" to lights, "sync" to false, "light_color" to "#ffb46b",
                    "light_brightness" to 70, "light_effect" to "fixed", "light_speed" to "medium", "light_colors" to emptyList<String>(), "light_offset" to 0,
                ),
            ),
        ) { copy(reference = JsonPrimitive(reference)) }
        deck(201, getString(Res.string.demo_deck_a), "deck_a", player(true, 60, 2), LIVING)
        deck(202, getString(Res.string.demo_deck_b), "deck_b", state("playing" to false, "volume" to 60, "favorites" to favorites, "favorite_arts" to listOf(songs[2].art, songs[0].art, songs[3].art)), null)
        add(
            203, "audio.mixer", listOf(TraitIds.AUDIO_MIXER), "ambiance", getString(Res.string.demo_mixer), null,
            state("crossfader" to 0, "master" to 100, "fade_s" to 8, "scenarios" to emptyList<String>(), "scenario_book" to "[]"),
        ) { copy(reference = JsonPrimitive("table")) }
        fun pads(id: Long, name: String, reference: String, labels: List<String>) = add(
            id, "button", listOf(TraitIds.BUTTON), "ambiance", name, null,
            state("buttons" to 8, "labels" to List(8) { labels.getOrElse(it) { "" } }, "colors" to List(8) { if (it < labels.size) listOf("#ffb46b", "#5d8dff", "#5be08a")[it] else "" }),
        ) { copy(reference = JsonPrimitive(reference)) }
        pads(204, "Pads A", "pads_a", listOf(getString(Res.string.demo_scene_dinner), getString(Res.string.demo_pad_movie), getString(Res.string.demo_pad_party)))
        pads(205, "Pads B", "pads_b", emptyList())
    }

    private fun put(d: DeviceView, s: JsonObject) {
        devices[d.id] = d.copy(state = JsonObject(d.state.orEmpty() + s))
    }

    private fun JsonObject.long(k: String) = (this[k] as? JsonPrimitive)?.longOrNull
    private fun JsonObject.number(k: String) = (this[k] as? JsonPrimitive)?.doubleOrNull
    private fun JsonObject.flag(k: String) = (this[k] as? JsonPrimitive)?.booleanOrNull
    private fun JsonObject.text(k: String) = (this[k] as? JsonPrimitive)?.contentOrNull
    private fun JsonObject.texts(k: String) = (this[k] as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.contentOrNull }

    // ---------- What moves by itself ----------

    private fun play(d: DeviceView, elapsed: Long) {
        val s = d.state ?: return
        var track = s.long("track")?.toInt() ?: return
        if (s.flag("playing") != true) return
        var at = (s.long("track_position") ?: 0) + elapsed
        while (at >= songs[track - 1].secs) {
            at -= songs[track - 1].secs
            track = track % songs.size + 1
        }
        put(d, JsonObject(song(track) + state("track_position" to at)))
    }

    /** The next collection: Tuesday, at 6. */
    private fun collection(): JsonObject {
        val now = DemoEnergy.now()
        val at = generateSequence(DemoEnergy.today()) { it.plus(1, DateTimeUnit.DAY) }
            .filter { it.dayOfWeek == DayOfWeek.TUESDAY }.map { DemoEnergy.startOf(it) + 6 * 3600 }.first { it > now }
        return state("busy" to false, "next_title" to binsNext, "next_at" to Instant.fromEpochSeconds(at).toString(), "next_in" to (at - now) / 60)
    }

    /** The share of the production a panel gives: they do not all see the sun the same way. */
    private fun share(id: Long) = (1 - ((id * 7) % 5) * 0.02) / PANELS

    private fun forecastState(): JsonObject {
        val today = DemoEnergy.today()
        val start = DemoEnergy.startOf(today)
        val next = DemoEnergy.startOf(today.plus(1, DateTimeUnit.DAY))
        fun sum(from: Long, to: Long) = (from until to step 900).sumOf { DemoEnergy.solar(it) / 4 } / 1000
        return state(
            "power" to DemoEnergy.solar(DemoEnergy.now()), "energy_today" to DemoEnergy.r1(sum(start, next)),
            "energy_remaining" to DemoEnergy.r1(sum(DemoEnergy.now(), next)),
            "energy_tomorrow" to DemoEnergy.r1(sum(next, DemoEnergy.startOf(today.plus(2, DateTimeUnit.DAY))) * 0.85),
        )
    }

    fun forecast(): DeviceForecast {
        val start = DemoEnergy.midnight()
        val end = DemoEnergy.startOf(DemoEnergy.today().plus(2, DateTimeUnit.DAY))
        return DeviceForecast(mapOf("power" to (start until end step 3600).map { listOf(it.toDouble(), DemoEnergy.solar(it)) }))
    }

    /** The measures of now, written into the devices. */
    fun refresh() {
        val t = DemoEnergy.now()
        val flow = DemoEnergy.flowsNow()
        val elapsed = t - playedAt
        playedAt = t
        for (d in all) {
            if (d.has(TraitIds.MEDIA_PLAYER) || d.has(TraitIds.AUDIO_DECK)) play(d, elapsed)
            if (d.has(TraitIds.CAMERA)) put(d, state("image_at" to t - t % 600, "last_event_at" to t - t % 600 - if (d.id == DOORBELL) 5400 else 0))
            if (d.has(TraitIds.SOLAR_PANEL)) {
                val part = share(d.id)
                put(d, state(
                    "power" to DemoEnergy.r1(flow.solar * part), "voltage" to 38.2, "current" to DemoEnergy.r1(flow.solar * part / 38.2),
                    "energy_today" to DemoEnergy.r1(DemoEnergy.energyToday(DemoEnergy.INVERTER) * part), "energy_total" to DemoEnergy.r1(6123.4 * part),
                    "inverter" to INVERTER_SERIAL, "port" to d.id - FIRST_PANEL + 1,
                ))
            }
            when (d.id) {
                DemoEnergy.GRID -> put(d, state("power" to flow.grid, "energy_in" to 8341.2, "energy_out" to 1922.6, "voltage" to 231))
                DemoEnergy.INVERTER -> put(d, state(
                    "power" to flow.solar, "energy_today" to DemoEnergy.r1(DemoEnergy.energyToday(d.id)), "energy_total" to 6123.4, "temperature" to 38.5, "panels" to PANELS,
                ))
                DemoEnergy.BATTERY -> put(d, state(
                    "power" to flow.battery, "soc" to flow.soc, "capacity" to DemoEnergy.CAPACITY / 1000,
                    "status" to when { flow.battery > 20 -> "charging"; flow.battery < -20 -> "discharging"; else -> "idle" },
                ))
                DemoEnergy.CHARGER -> {
                    val watts = DemoEnergy.power(d.id)
                    put(d, state(
                        "status" to if (watts > 0) "charging" else "plugged", "vehicle" to true, "power" to watts,
                        "session_energy" to DemoEnergy.r1(DemoEnergy.energyToday(d.id)), "session_secs" to if (watts > 0) 5400 else 0,
                    ))
                }
                DemoEnergy.WATER_HEATER -> DemoEnergy.power(d.id).let { put(d, state("power" to it, "on" to (it > 0))) }
                DemoEnergy.WASHER, DemoEnergy.TV_PLUG, DemoEnergy.FRIDGE, DemoEnergy.TOWEL_RAIL, DemoEnergy.BEDROOM_HEATER ->
                    put(d, state("power" to DemoEnergy.power(d.id)))
                FORECAST -> put(d, forecastState())
                BINS -> put(d, collection())
            }
        }
    }

    // ---------- The commands ----------

    private val usualPower = mapOf(DemoEnergy.WATER_HEATER to 1800.0, DemoEnergy.WASHER to 420.0, DemoEnergy.TV_PLUG to 95.0, DemoEnergy.FRIDGE to 85.0)
    private val heaterPower = mapOf("comfort" to 750.0, "eco" to 200.0)

    private fun toggled(list: List<String>, value: String?) = if (value == null) list else if (value in list) list - value else list + value

    /** Applies an action to a device, as its module would; the device as it is after it. */
    fun act(id: Long, trait: String, action: String, p: JsonObject): DeviceView? {
        val d = devices[id] ?: return null
        val s = d.state ?: state()
        when ("$trait.$action") {
            "light.set" -> put(d, JsonObject(state("on" to true) + (p - "transition_ms") + when {
                "color" in p -> state("mode" to "color")
                "color_temp" in p -> state("mode" to "white")
                else -> state()
            }))
            "switch.relay.set" -> {
                put(d, state("on" to p["on"]))
                usualPower[id]?.let { DemoEnergy.choose(id, if (p.flag("on") == true) it else 0.0) }
            }
            "climate.heater.set" -> {
                put(d, state("mode" to p["mode"]))
                DemoEnergy.choose(id, heaterPower[p.text("mode")] ?: 0.0)
            }
            "cover.position.set" -> put(d, state("position" to p["position"], "target" to p["position"], "moving" to "stopped"))
            "cover.position.stop" -> put(d, state("moving" to "stopped"))
            "ev.charger.start", "ev.charger.set_limit" -> {
                val amps = p.long("limit") ?: s.long("limit") ?: 16
                put(d, JsonObject(state("limit" to amps) + if (action == "start") state("paused" to false) else state()))
                if (action == "start" || s.text("status") == "charging") DemoEnergy.choose(id, amps * 230.0)
            }
            "ev.charger.stop" -> {
                put(d, state("paused" to true))
                DemoEnergy.choose(id, 0.0)
            }
            "ev.charger.lock" -> put(d, state("locked" to p["locked"]))
            "ev.charger.set_auto_limit" -> put(d, state("auto_limit" to p["on"]))
            "lock.set" -> put(d, state("locked" to p["locked"], "status" to if (p.flag("locked") == true) "locked" else "unlocked"))
            "lock.open" -> put(d, state("locked" to false, "status" to "open"))
            "vacuum.start" -> put(d, state("status" to "cleaning", "area" to 0, "duration" to 0))
            "vacuum.pause" -> put(d, state("status" to "paused"))
            "vacuum.stop" -> put(d, state("status" to "idle"))
            "vacuum.dock" -> put(d, state("status" to "docked"))
            "button.press" -> put(d, state("last_button" to (p.long("button") ?: 1), "last_press" to (p.text("press") ?: "single"), "last_at" to DemoEnergy.now()))
            "ventilation.room.boost", "ventilation.unit.boost" -> put(d, state("boost" to true, "boost_remaining" to (p.long("minutes") ?: 30) * 60))
            "ventilation.room.stop_boost", "ventilation.unit.stop_boost" -> put(d, state("boost" to false, "boost_remaining" to null))
            "ventilation.room.set_profile" -> put(d, state("profile" to p["profile"]))
            "media.tv.select_input" -> put(d, state("on" to true, "input" to p["input"], "app" to null, "title" to null))
            "media.tv.launch_app" -> put(d, state("on" to true, "app" to p["app"], "title" to null, "playing" to false))
            "media.player.next", "audio.deck.next", "media.player.previous", "audio.deck.previous" -> {
                val n = songs.size
                val track = s.long("track")?.toInt() ?: n
                put(d, song((track + if (action == "next") 0 else n - 2) % n + 1))
            }
            "media.player.play_track", "audio.deck.play_track" -> p.long("track")?.toInt()?.takeIf { it in 1..songs.size }?.let {
                put(d, JsonObject(song(it) + state("playing" to true)))
            }
            "media.player.play_favorite", "audio.deck.play_favorite" -> put(d, JsonObject(
                player(true, s.long("volume")?.toInt() ?: 40, favorites.indexOf(p.text("favorite")).coerceAtLeast(0) + 1) + state("favorite" to p["favorite"]),
            ))
            "media.player.seek", "audio.deck.seek" -> put(d, state("track_position" to p["position"]))
            "media.player.tone", "audio.deck.tone", "media.player.play_mode", "audio.deck.play_mode" -> put(d, p)
            "audio.deck.clear_queue" -> put(d, state("queue" to emptyList<String>(), "track" to null, "title" to null, "playing" to false))
            "audio.deck.set_lights" -> put(d, JsonObject(p.mapNotNull { (k, v) ->
                when (k) {
                    "sync" -> k to v
                    "color", "brightness", "effect", "speed" -> "light_$k" to v
                    else -> null
                }
            }.toMap()))
            "audio.deck.toggle_light" -> put(d, state("deck_lights" to toggled(s.texts("deck_lights"), p.text("light"))))
            "audio.deck.toggle_room" -> put(d, state("rooms" to toggled(s.texts("rooms"), p.text("room"))))
            "audio.deck.toggle_speaker" -> put(d, state("zone_speakers" to toggled(s.texts("zone_speakers"), p.text("speaker"))))
            "audio.mixer.fade" -> put(d, state("crossfader" to p["crossfader"]))
            // What sets fields of the state by their name (a TV, a speaker, a vacuum, a mixer).
            else -> if (action == "set") put(d, p)
        }
        refresh()
        return devices[id]
    }

    // ---------- The history ----------

    private fun wave(mean: Double, swing: Double, phase: Long = 0) = { ts: Long -> mean + swing * sin((DemoEnergy.hourOf(ts) - 9 + phase) / 24 * 2 * PI) }

    /** The fields of a device that have a history, and their value at a time. */
    fun fields(d: DeviceView): Map<String, (Long) -> Double> {
        val s = d.state ?: state()
        return when {
            d.id == DemoEnergy.GRID -> mapOf("power" to { DemoEnergy.flowsAt(it).grid })
            d.id == DemoEnergy.INVERTER || d.id == FORECAST -> mapOf("power" to DemoEnergy::solar)
            d.id == DemoEnergy.BATTERY -> mapOf("soc" to { DemoEnergy.flowsAt(it).soc }, "power" to { DemoEnergy.flowsAt(it).battery })
            d.has(TraitIds.SOLAR_PANEL) -> mapOf("power" to { DemoEnergy.solar(it) * share(d.id) })
            d.has(TraitIds.ENERGY_POWER) -> mapOf("power" to { DemoEnergy.power(d.id, it) })
            d.has(TraitIds.CLIMATE_ZONE) -> mapOf(
                "room_temp" to { ts -> 20.6 + (d.id % 3) * 0.4 + 0.7 * sin((DemoEnergy.hourOf(ts) - 9) / 12 * PI) + 0.1 * sin(ts / 2400.0) },
                "humidity" to { ts -> 46 + d.id % 4 + 3 * sin(ts / 9000.0) },
            )
            d.has(TraitIds.VENTILATION_ROOM) -> buildMap {
                val humidity = wave((s.number("humidity") ?: 50.0) - 6, 3.0)
                put("humidity") { ts -> humidity(ts) + 8 * max(0.0, sin((DemoEnergy.hourOf(ts) - 6) / 3 * PI)) }
                put("flow") { ts -> (s.number("flow") ?: 40.0) * (0.8 + 0.2 * sin(ts / 7000.0)) }
                s.number("co2")?.let { put("co2", wave(it, 120.0, d.id)) }
            }
            d.has(TraitIds.VENTILATION_UNIT) -> mapOf("flow" to { ts -> 110 + 25 * sin(ts / 6000.0) })
            d.has(TraitIds.ENVIRONMENT_SENSOR) -> buildMap {
                for ((field, swing) in listOf("temperature" to 0.8, "humidity" to 4.0, "co2" to 180.0)) s.number(field)?.let { put(field, wave(it, swing, d.id)) }
            }
            else -> emptyMap()
        }
    }

    fun history(d: DeviceView, hours: Int, bucket: Int): DeviceHistory {
        val end = DemoEnergy.now()
        val step = bucket.toLong().coerceAtLeast(300)
        // Not before the oldest day the energy is known of.
        val oldest = end - DemoEnergy.DAYS * 86_400L
        val start = maxOf(end - hours * 3600L, oldest)
        val series = fields(d).mapValues { (_, f) ->
            (start - start % step..end step step).map { listOf(it.toDouble(), DemoEnergy.r1(f(it))) }
        }
        return DeviceHistory(step, series, oldest, if (d.has(TraitIds.CLIMATE_HEATER)) heaterModes(start, end, d.state?.text("mode") ?: "eco") else emptyList())
    }

    private val heaterDay = listOf(0 to "eco", 6 to "comfort", 8 to "eco", 19 to "comfort", 22 to "eco")

    /** The usual modes of each day, and the mode of now at the end. */
    private fun heaterModes(from: Long, end: Long, mode: String): List<ModePeriod> {
        val first = DemoEnergy.midnight() - round((DemoEnergy.midnight() - from) / 86_400.0 + 1).toLong() * 86_400
        val modes = (first..end step 86_400).flatMap { day ->
            heaterDay.mapIndexed { i, (hour, m) -> ModePeriod(day + hour * 3600L, day + (heaterDay.getOrNull(i + 1)?.first ?: 24) * 3600L, m) }
        }.map { it.copy(since = maxOf(it.since, from), until = minOf(it.until, end)) }.filter { it.until > it.since }
        val last = modes.lastOrNull()?.takeIf { it.mode != mode } ?: return modes
        val since = maxOf(last.since, end - 60)
        return modes.dropLast(1) + last.copy(until = since) + ModePeriod(since, end, mode)
    }
}
