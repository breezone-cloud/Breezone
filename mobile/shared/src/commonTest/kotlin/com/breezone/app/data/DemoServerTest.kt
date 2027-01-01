package com.breezone.app.data

import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.bodyAsBytes
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpMethod
import io.ktor.http.contentType
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class DemoServerTest {
    private val http = demoHttpClient()

    private suspend fun ask(path: String, method: HttpMethod = HttpMethod.Get, body: String? = null) = http.request(DEMO_URL + path) {
        this.method = method
        if (body != null) {
            contentType(ContentType.Application.Json)
            setBody(body)
        }
    }

    private suspend inline fun <reified T> get(path: String): T {
        val response = ask(path)
        assertEquals(200, response.status.value, path)
        return FzJson.decodeFromString(response.bodyAsText())
    }

    private suspend fun act(id: Long, trait: String, action: String, params: kotlinx.serialization.json.JsonObject = buildJsonObject {}): DeviceView =
        FzJson.decodeFromString(ask("/api/devices/$id/actions", HttpMethod.Post, FzJson.encodeToString(DeviceActionInput(trait, action, params))).bodyAsText())

    @Test
    fun theDevicesFollowTheCatalog() = runTest {
        val catalog = FzJson.parseToJsonElement(ask("/api/traits").bodyAsText()).jsonArray.map { it.jsonObject }
            .associateBy { "${it["trait"]!!.jsonPrimitive.content}@${it["version"]!!.jsonPrimitive.content}" }
        val devices = get<List<DeviceView>>("/api/devices")
        assertEquals(devices.size, devices.distinctBy { it.id }.size)
        for (d in devices) {
            val fields = d.traits.flatMap { assertNotNull(catalog[it], "${d.name}: $it")["state"]!!.jsonArray.map { f -> f.jsonObject } }.associateBy { it["name"]!!.jsonPrimitive.content }
            for ((name, value) in d.state.orEmpty()) {
                val field = assertNotNull(fields[name], "${d.name}: $name")
                val values = (field["values"] as? JsonArray)?.map { it.jsonPrimitive.content }
                if (field["type"]?.jsonPrimitive?.content == "enum" && value != JsonNull) assertTrue((value as JsonPrimitive).contentOrNull in values!!, "${d.name}: $name")
            }
        }
    }

    @Test
    fun theEnergyBalances() = runTest {
        val live = get<EnergyLive>("/api/energy/live")
        assertEquals(live.home!!, live.grid!! + live.solar!! - live.battery!!, 0.01)
        for (p in get<EnergyDay>("/api/energy/day").points) assertEquals(p.home!!, p.grid!! + p.solar!! - p.battery!!, 0.01)
        assertEquals(400, get<List<DayEnergy>>("/api/energy/days?days=400").size)
    }

    @Test
    fun itDoesWhatItIsTold() = runTest {
        assertEquals("false", act(101, "light", "set", buildJsonObject { put("on", false) }).state!!["on"].toString())
        assertEquals("false", act(165, "lock", "set", buildJsonObject { put("locked", false) }).state!!["locked"].toString())
        assertEquals("cleaning", act(164, "vacuum", "start").state!!["status"]!!.jsonPrimitive.content)
        assertEquals(1800.0, act(123, "switch.relay", "set", buildJsonObject { put("on", true) }).stateAs(EnergyPowerState.serializer())!!.power)
        assertEquals(1800.0, get<EnergyLive>("/api/energy/live").consumers.first { it.deviceId == 123L }.power)
        assertEquals("comfort", act(182, "climate.heater", "set", buildJsonObject { put("mode", "comfort") }).state!!["mode"]!!.jsonPrimitive.content)
        val heater = get<DeviceHistory>("/api/devices/182/history?hours=24&points=48")
        assertEquals("comfort", heater.modes.last().mode)
    }

    @Test
    fun everyScreenHasItsData() = runTest {
        for (c in get<List<Charted>>("/api/devices/charted")) {
            val series = get<DeviceHistory>("/api/devices/${c.deviceId}/history?hours=24&points=48").series
            for (f in c.fields) assertTrue(series.getValue(f).size > 40, "${c.deviceId} $f")
        }
        assertEquals("ambiance", get<List<UiPage>>("/api/ui/pages").single().id)
        val charging = get<ChargingView>("/api/devices/124/charging")
        val rules = get<List<Automation>>("/api/automations").map { it.id }
        assertTrue(charging.automations.all { it.id in rules })
        assertTrue(get<SurplusView>("/api/surplus").loads.all { it.automationId in rules })
        assertEquals(2, get<SheddingView>("/api/shedding").devices.size)
        assertTrue(get<DeviceForecast>("/api/devices/129/forecast").series.getValue("power").isNotEmpty())
        for (id in listOf(166, 167)) assertTrue(ask("/api/devices/$id/picture").bodyAsBytes().size > 1000)
        assertEquals(403, ask("/api/devices/101/picture").status.value)
        assertEquals(403, ask("/api/users").status.value)
    }

    @Test
    fun aDashboardOfOnesOwnIsAddedRenamedAndDeleted() = runTest {
        val boards = "/api/installations/1/menu/mine/boards"
        suspend fun send(method: HttpMethod, path: String, board: MenuBoard): MenuItem = FzJson.decodeFromString(ask(path, method, FzJson.encodeToString(board)).bodyAsText())
        val added = send(HttpMethod.Post, boards, MenuBoard("Mes plantes", "tree"))
        val renamed = send(HttpMethod.Put, "$boards/${added.id}", MenuBoard("Jardin", "sun"))
        assertEquals(listOf(renamed), get<InstallationMenu>("/api/installations/1/menu").items)
        assertEquals(MenuItem(added.id, board = MenuBoard("Jardin", "sun"), mine = true), renamed)
        assertEquals(200, ask("$boards/${added.id}", HttpMethod.Delete).status.value)
        assertEquals(emptyList(), get<InstallationMenu>("/api/installations/1/menu").items)
    }
}
