package com.breezone.app.data

import com.breezone.app.ui.components.measureScale
import com.breezone.app.ui.home.roomDevices
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.test.Test
import kotlin.test.assertEquals

class MeasuresTest {
    private fun field(name: String, unit: String? = null, history: Boolean = true, unitFrom: String? = null) =
        CatalogField(name, "number", unit, unitFrom = unitFrom, history = history, label = ModuleLabel(name, name, name))

    private fun trait(name: String, vararg state: CatalogField, commanded: List<CatalogField> = emptyList()) =
        CatalogTrait(name, 1, state.toList(), listOf(CatalogAction("set", params = commanded)))

    private val catalog = listOf(
        trait("climate.zone", field("room_temp", "°C"), field("humidity", "%"), field("setpoint", "°C"), field("battery", "%", history = false), commanded = listOf(field("setpoint"))),
        trait("environment.sensor", field("temperature", "°C"), field("humidity", "%"), field("co2", "ppm")),
        trait("light", field("brightness", "%"), commanded = listOf(field("brightness"))),
        trait("energy.power", field("power", "W")),
        trait("energy.meter", field("energy_in", "kWh")),
        trait("solar.inverter", field("temperature", "°C")),
        trait("generic.sensor", field("value", unitFrom = "unit")),
    )

    private fun device(id: Long, vararg traits: String, unit: String? = null, room: Long = 1, node: Long? = null) = DeviceView(
        id = id, name = "d$id", traits = traits.map { "$it@1" }, roomId = room, sourceId = 1, nodeId = node,
        state = unit?.let { buildJsonObject { put("unit", it) } } ?: JsonObject(emptyMap()),
    )

    @Test
    fun countersAndWhatHasNoHistoryAreLeftOut() {
        assertEquals(listOf("power"), device(1, "energy.power", "energy.meter").measures(catalog).map { it.field })
        assertEquals(listOf("room_temp", "humidity", "setpoint"), device(1, "climate.zone").measures(catalog).map { it.field })
    }

    @Test
    fun aDeviceHasOneChartUpToTwoUnits() {
        assertEquals(1, deviceCharts(device(1, "climate.zone").measures(catalog)).size)
        assertEquals(3, deviceCharts(device(1, "environment.sensor").measures(catalog)).size)
        assertEquals(emptyList(), deviceCharts(emptyList()))
    }

    @Test
    fun aRoomHasOneChartPerMeasure() {
        val charts = roomCharts(
            listOf(
                device(1, "light"), device(2, "energy.power"), device(3, "climate.zone"), device(4, "environment.sensor"),
                device(5, "solar.inverter"), device(6, "generic.sensor", unit = "L"), device(7, "generic.sensor", unit = "bar"),
            ),
            catalog,
        )
        fun lines(key: String) = charts.first { it.key == key }.lines.map { it.device.id to it.measure.field }
        assertEquals(listOf("temperature", "humidity", "co2", "power"), charts.take(4).map { it.key })
        assertEquals(listOf(3L to "room_temp", 3L to "setpoint", 4L to "temperature"), lines("temperature"))
        assertEquals(listOf(3L to "humidity", 4L to "humidity"), lines("humidity"))
        assertEquals(listOf("brightness"), charts.filter { it.extra }.map { it.key }, "what is commanded is shown when asked")
        assertEquals(listOf(6L to "value"), lines("value L"), "two units never share a chart")
    }

    @Test
    fun aRoomShowsNothingOfAnotherInstallation() {
        val home = Installation(id = 1, name = "Maison", access = "local")
        val office = Installation(id = 2, name = "Bureau", access = "node", node = NodeRef(id = 7, name = "Bureau"))
        val servers = listOf(ServerState(ServerAccount("s", "http://192.168.1.2", "Serveur", "admin"), installations = listOf(home, office), loaded = true))
        val all = mapOf("s" to ServerDevices(listOf(device(1, "environment.sensor"), device(2, "environment.sensor", node = 7)), listOf(Room(1, "Salon")), loaded = true))
        assertEquals(listOf(1L), roomDevices(servers.devicesOf(all, "s", home.id).devices, 1, catalog).map { it.id })
        assertEquals(listOf(2L), roomDevices(servers.devicesOf(all, "s", office.id).devices, 1, catalog).map { it.id })
    }

    @Test
    fun theScaleSuitsTheUnit() {
        assertEquals(0.0 to 100.0, measureScale("%", listOf(40.0, 60.0)))
        assertEquals(0.0 to 10.0, measureScale("W", listOf(0.0, 2.0)))
        assertEquals(18.0 to 22.0, measureScale("°C", listOf(19.0, 21.0)))
    }
}
