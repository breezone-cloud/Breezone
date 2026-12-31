package com.breezone.app.data

import com.breezone.app.resources.*
import io.ktor.http.HttpMethod
import kotlinx.datetime.DateTimeUnit
import kotlinx.datetime.LocalDate
import kotlinx.datetime.minus
import org.jetbrains.compose.resources.getString
import kotlin.math.PI
import kotlin.math.max
import kotlin.math.sin

/**
 * The modules of the demonstration: a device of each kind ([DemoDevices]), their energy
 * ([DemoEnergy]), the charging ([DemoCharging]), the weather and a few automations, so that every
 * screen of the app has something to show. Their measures follow the time of day.
 */
internal object DemoModules {
    private const val HUE = 1L
    private const val WATER_HEATER_RULE = 2L

    /** The page of the Ambiance module, as its manifest describes it (`modules/ambiance/manifest.json`). */
    private const val PAGES = """[{"module":"ambiance","id":"ambiance","label":{"en":"Ambience","es":"Ambiente","fr":"Ambiance"},"icon":"speaker","blocks":[
        {"block":"devices","kind":"light","style":"spots"},{"block":"devices","kind":"speaker","style":"stage"},
        {"block":"console","dock":"bottom","parts":[{"block":"deck","reference":"deck_a","pads":"pads_a"},{"block":"mixer","reference":"table"},{"block":"deck","reference":"deck_b","pads":"pads_b"}]},
        {"block":"library","decks":["deck_a","deck_b"]}]}]"""

    private var scenes: List<SceneView> = emptyList()
    private var automations = emptyList<Automation>()
    private var catalog: String? = null

    /** The catalog of the server, generated from its contracts. */
    private suspend fun catalog() = catalog ?: Res.readBytes("files/demo/traits.json").decodeToString().also { catalog = it }

    /** What a camera sees; null for any other device. */
    suspend fun picture(id: Long?): ByteArray? {
        DemoDevices.ensure()
        return DemoDevices.find(id)?.takeIf { it.has(TraitIds.CAMERA) }?.let { Res.readBytes("files/demo/camera-$id.jpg") }
    }

    private suspend fun ensure() {
        DemoDevices.ensure()
        if (automations.isNotEmpty()) return
        val living = getString(Res.string.demo_zone_living)
        scenes = listOf(
            SceneView(HUE, "reading", getString(Res.string.demo_scene_reading), living, listOf(101)),
            SceneView(HUE, "relax", getString(Res.string.demo_scene_relax), living, listOf(101, 105)),
            SceneView(HUE, "dinner", getString(Res.string.demo_scene_dinner), getString(Res.string.demo_room_kitchen), listOf(102)),
        )
        val t = DemoEnergy.now()
        automations = listOf(
            Automation(
                id = 1, name = getString(Res.string.demo_automation_shutters),
                summary = AutomationSummary(
                    triggers = listOf(getString(Res.string.demo_automation_shutters_when)),
                    actions = listOf(getString(Res.string.demo_automation_shutters_then)),
                ),
                status = AutomationStatus(nextAt = DemoEnergy.midnight() + 18 * 3600),
                lastRunAt = t - 20 * 3600,
            ),
            Automation(
                id = WATER_HEATER_RULE, name = getString(Res.string.demo_automation_heater),
                summary = AutomationSummary(
                    triggers = listOf(getString(Res.string.demo_automation_heater_when)),
                    conditions = listOf(getString(Res.string.demo_automation_heater_if)),
                    joined = "et",
                    actions = listOf(getString(Res.string.demo_automation_heater_then)),
                ),
                status = AutomationStatus(value = max(0.0, -DemoEnergy.flowsNow().grid), unit = "W", conditions = listOf(true)),
                lastRunAt = DemoEnergy.midnight() + (11.5 * 3600).toLong(),
            ),
            Automation(
                id = 3, name = getString(Res.string.demo_automation_home),
                summary = AutomationSummary(
                    triggers = listOf(getString(Res.string.demo_automation_home_when)),
                    conditions = listOf(getString(Res.string.demo_automation_home_if)),
                    joined = "et",
                    actions = listOf(getString(Res.string.demo_automation_home_then), getString(Res.string.demo_automation_home_then2)),
                ),
                status = AutomationStatus(conditions = listOf(DemoEnergy.hourOf(t) > 18.0)),
                lastRunAt = t - 22 * 3600,
            ),
            Automation(
                id = 4, name = getString(Res.string.demo_automation_vacuum),
                summary = AutomationSummary(
                    triggers = listOf(getString(Res.string.demo_automation_vacuum_when)),
                    conditions = listOf(getString(Res.string.demo_automation_vacuum_if)),
                    joined = "et",
                    actions = listOf(getString(Res.string.demo_automation_vacuum_then)),
                ),
                status = AutomationStatus(conditions = listOf(DemoEnergy.hourOf(t) in 9.0..18.0)),
                lastRunAt = t - 26 * 3600,
            ),
            Automation(
                id = 5, name = getString(Res.string.demo_automation_leak),
                summary = AutomationSummary(
                    triggers = listOf(getString(Res.string.demo_automation_leak_when)),
                    actions = listOf(getString(Res.string.demo_automation_leak_then)),
                ),
            ),
            Automation(
                id = DemoCharging.RULE, name = getString(Res.string.demo_automation_car),
                summary = AutomationSummary(
                    triggers = listOf(getString(Res.string.demo_automation_car_when), getString(Res.string.demo_automation_car_when2)),
                    conditions = listOf(getString(Res.string.demo_automation_car_if)),
                    joined = "et",
                    actions = listOf(getString(Res.string.demo_automation_car_then)),
                    otherwise = listOf(getString(Res.string.demo_automation_car_else)),
                ),
                status = AutomationStatus(nextAt = listOf(7, 22, 31).map { DemoEnergy.midnight() + it * 3600 }.first { it > t }),
                lastRunAt = listOf(-2, 7, 22).map { DemoEnergy.midnight() + it * 3600 }.last { it <= t },
            ),
        )
    }

    private fun weather(): WeatherView {
        val t = DemoEnergy.now()
        val base = DemoEnergy.midnight()
        val temp = { ts: Long -> DemoEnergy.r1(10.5 + 5.5 * sin((DemoEnergy.hourOf(ts) - 9) / 24 * 2 * PI)) }
        return WeatherView(
            weather = WeatherReport(
                place = "Annecy", temperature = temp(t), apparent = DemoEnergy.r1(temp(t) - 1.5), code = 2, wind = 11.0,
                todayMin = 6.0, todayMax = 16.0, credit = "Open-Meteo.com",
                hours = (1..12).map { i ->
                    val ts = t - t % 3600 + i * 3600L
                    WeatherHour(ts, temp(ts), if (i in 5..7) 3 else if (i > 9) 61 else 1, if (i > 9) 60.0 else 5.0)
                },
            ),
            sun = SunTimes(base + (7.6 * 3600).toLong(), base + (17.4 * 3600).toLong()),
        )
    }

    private suspend fun price(): PriceView {
        val start = DemoEnergy.midnight()
        val slots = listOf(
            Triple(0, 6, false), Triple(6, 22, true), Triple(22, 30, false), Triple(30, 46, true), Triple(46, 48, false),
        ).map { (from, to, peak) ->
            PricePeriod(start + from * 3600, start + to * 3600, if (peak) 0.2065 else 0.1579, getString(if (peak) Res.string.demo_price_peak else Res.string.demo_price_offpeak))
        }
        val now = slots.last { it.start <= DemoEnergy.now() }
        return PriceView(currency = "EUR", now = PriceAt(now.price, now.slot), periods = slots)
    }

    private suspend fun device(id: Long?, what: String, method: HttpMethod, path: String, query: (String) -> String?, body: suspend () -> String): String? {
        val d = DemoDevices.find(id) ?: return null
        return when (what) {
            "history" -> {
                val hours = query("hours")?.toIntOrNull() ?: 24
                val bucket = query("bucket")?.toIntOrNull() ?: (hours * 3600 / (query("points")?.toIntOrNull() ?: 96))
                FzJson.encodeToString(DemoDevices.history(d, hours.coerceAtLeast(1), bucket))
            }
            "actions" -> {
                val input = FzJson.decodeFromString(DeviceActionInput.serializer(), body())
                DemoDevices.act(d.id, input.trait, input.action, input.params)?.let { FzJson.encodeToString(it) }
            }
            "forecast" -> if (d.id == DemoDevices.FORECAST) FzJson.encodeToString(DemoDevices.forecast()) else null
            "charging" -> if (d.id == DemoEnergy.CHARGER) DemoCharging.handle(path, method, body) else null
            else -> null
        }
    }

    /** Answers a request of the modules' API; null when it is not one of theirs. */
    suspend fun handle(path: String, method: HttpMethod, query: (String) -> String?, body: suspend () -> String): String? {
        ensure()
        DemoDevices.refresh()
        val parts = path.trim('/').split('/')
        val devices = DemoDevices.all
        return when {
            path == "/api/devices" -> FzJson.encodeToString(devices)
            path == "/api/traits" -> catalog()
            path == "/api/ui/pages" -> PAGES
            path == "/api/rooms" -> FzJson.encodeToString(DemoDevices.rooms)
            path == "/api/scenes" -> FzJson.encodeToString(scenes)
            path.startsWith("/api/scenes/") -> "{}"
            path == "/api/devices/charted" ->
                FzJson.encodeToString(devices.mapNotNull { d -> DemoDevices.fields(d).keys.toList().takeIf { it.isNotEmpty() }?.let { Charted(d.id, it) } })
            parts.size >= 4 && parts[1] == "devices" -> device(parts[2].toLongOrNull(), parts[3], method, path, query, body)
            path.startsWith("/api/charging/") -> DemoCharging.handle(path, method, body)
            path == "/api/surplus" -> FzJson.encodeToString(DemoCharging.surplus(ChargeRuleRef(WATER_HEATER_RULE, getString(Res.string.demo_automation_heater))))
            path == "/api/shedding" -> FzJson.encodeToString(DemoCharging.shedding())
            path == "/api/timers" && method == HttpMethod.Get -> "[]"
            path == "/api/energy/live" -> FzJson.encodeToString(DemoEnergy.live(devices))
            path == "/api/energy/day" -> FzJson.encodeToString(DemoEnergy.day(query("date")?.let { runCatching { LocalDate.parse(it) }.getOrNull() }, devices))
            path == "/api/energy/days" -> FzJson.encodeToString(DemoEnergy.lastDays(query("days")?.toIntOrNull() ?: 30, devices))
            path == "/api/energy/range" -> FzJson.encodeToString(EnergyRange(DemoEnergy.today().minus(DemoEnergy.DAYS - 1, DateTimeUnit.DAY).toString()))
            path == "/api/weather" -> FzJson.encodeToString(weather())
            parts.size == 5 && parts[1] == "installations" && parts[3] == "electricity" && parts[4] == "price" -> FzJson.encodeToString(price())
            path == "/api/presence" -> FzJson.encodeToString(Presence(me = true, someoneHome = true))
            path == "/api/automations" -> FzJson.encodeToString(automations)
            path == "/api/automations/settings" -> FzJson.encodeToString(AutomationSettings())
            path == "/api/automations/unreadable" -> "[]"
            parts.size == 4 && parts[1] == "automations" && parts[3] == "enabled" -> {
                val id = parts[2].toLongOrNull()
                val on = FzJson.decodeFromString(EnabledBody.serializer(), body()).enabled
                automations = automations.map { if (it.id == id) it.copy(enabled = on) else it }
                automations.firstOrNull { it.id == id }?.let { FzJson.encodeToString(it) }
            }
            parts.size == 4 && parts[1] == "automations" && parts[3] == "run" -> FzJson.encodeToString(AutomationRunResult())
            parts.size == 4 && parts[1] == "automations" && parts[3] == "runs" -> "[]"
            else -> null
        }
    }
}
