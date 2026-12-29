package com.breezone.app.ui.home3d

import androidx.compose.ui.geometry.Offset
import com.breezone.app.data.DeviceView
import com.breezone.app.data.EnergyConsumer
import com.breezone.app.data.EnergyLive
import com.breezone.app.data.FzJson
import com.breezone.app.data.HomePlan
import com.breezone.app.data.PlanBuilding
import com.breezone.app.data.PlanLevel
import com.breezone.app.data.PlanRoom
import com.breezone.app.data.PlanSite
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class HomeEnergyTest {
    private fun square(x: Double) = listOf(listOf(x, 0.0), listOf(x + 4, 0.0), listOf(x + 4, 4.0), listOf(x, 4.0))
    private val plan = HomePlan(
        PlanSite(20.0, 20.0),
        listOf(PlanBuilding("b", levels = listOf(PlanLevel("l", rooms = listOf(PlanRoom("living", roomId = 1, poly = square(0.0)), PlanRoom("kitchen", roomId = 2, poly = square(4.0))))))),
    )

    private fun device(id: Long, room: Long?, traits: String, state: String) =
        FzJson.decodeFromString<DeviceView>("""{"id":$id,"name":"d$id","room_id":$room,"traits":[$traits],"available":true,"state":$state}""")

    @Test
    fun eachMeasureGoesToItsRoom() {
        val live = EnergyLive(
            home = 900.0,
            consumers = listOf(
                EnergyConsumer("Four", deviceId = 1, power = 400.0),
                EnergyConsumer("Télé", deviceId = 2, power = 100.0),
                EnergyConsumer("Cuisine", roomId = 2, power = 50.0),
                EnergyConsumer("Portail", deviceId = 3, power = 20.0),
                EnergyConsumer("Hier", roomId = 1, power = 70.0, measuredAt = 5),
            ),
        )
        val devices = listOf(device(1, 1, "", "{}"), device(2, 1, "", "{}"), device(3, 1, "", "{}"))
        // The oven is placed in the kitchen, whatever its room says; the gate on the land.
        val e = assertNotNull(homeEnergy(plan, live, devices, mapOf(1L to "kitchen", 3L to null)))
        assertEquals(mapOf("kitchen" to 450.0, "living" to 100.0), e.rooms)
        assertEquals(4, e.uses.size)
        assertEquals(mapOf("kitchen" to 8, "living" to 2), e.staged().heat)
    }

    @Test
    fun theChargerAndTheBatteryAreRead() {
        val devices = listOf(
            device(1, null, "\"ev.charger@1\"", """{"status":"charging","power":2300}"""),
            device(2, null, "\"energy.battery@1\"", """{"soc":72}"""),
        )
        val e = assertNotNull(homeEnergy(plan, EnergyLive(battery = -200.0, solar = 3.0), devices, emptyMap()))
        assertEquals(2300.0, e.power[Flow.Car])
        assertTrue(e.plugged)
        assertEquals(StagedEnergy(mapOf(Flow.Solar to 0, Flow.Battery to -1, Flow.Car to 1), 14, emptyMap()), e.staged())
        assertNull(homeEnergy(plan, EnergyLive(), devices, emptyMap()))
        assertNull(homeEnergy(plan, null, devices, emptyMap()))
    }

    @Test
    fun whatAnotherServerSharesIsLeftOut() {
        val devices = listOf(
            device(1, null, "\"ev.charger@1\"", """{"status":"charging","power":7000}""").copy(nodeId = 7),
            device(2, null, "\"energy.battery@1\"", """{"soc":80}"""),
            device(3, null, "\"energy.battery@1\"", """{"soc":20}""").copy(nodeId = 7),
        )
        val e = assertNotNull(homeEnergy(plan, EnergyLive(grid = 300.0), devices, emptyMap()))
        assertEquals(mapOf(Flow.Grid to 300.0), e.power)
        assertEquals(80.0, e.soc)
    }

    private fun Dots.area(): Double {
        fun at(i: Int) = positions[3 * indices[i]].toDouble() to positions[3 * indices[i] + 2].toDouble()
        return (indices.indices step 3).sumOf { i ->
            val (a, b, c) = Triple(at(i), at(i + 1), at(i + 2))
            // Seen from above, counter-clockwise.
            -((b.first - a.first) * (c.second - a.second) - (b.second - a.second) * (c.first - a.first)) / 2
        }
    }

    @Test
    fun theFloorOfARoomIsWhole() {
        val corner = listOf(listOf(0.0, 0.0), listOf(6.0, 0.0), listOf(6.0, 2.0), listOf(3.0, 2.0), listOf(2.0, 2.0), listOf(2.0, 5.0), listOf(0.0, 5.0))
        for (poly in listOf(corner, corner.asReversed())) assertTrue(abs(assertNotNull(floorOf(poly, 0f)).area() - 18) < 1e-3)
        assertNull(floorOf(corner.take(2), 0f))
    }

    @Test
    fun theLinesGoWhereTheWebSays() {
        val places = SceneEnergy("b", mapOf("grid" to listOf(listOf(0f, 0f, 0f), listOf(9f, 0f, 0f))), mapOf("meter" to listOf(9f, 1f, 0f)))
        val way = assertNotNull(places.pathOf(Flow.Grid, null))
        // The tip of an arrow comes last of its ring: it points to the meter, then away from it.
        fun tip(back: Boolean) = arrows(way, back).let { it.positions[it.positions.size - 3] - it.positions[it.positions.size - 6] }
        assertTrue(tip(false) > 0 && tip(true) < 0)
        assertNull(places.pathOf(Flow.Car, null))
        assertEquals(5f, assertNotNull(places.pathOf(Flow.Car, floatArrayOf(5f, 1f, 5f))).last()[0])
        for (d in listOf(tube(way), arrows(way, false))) assertTrue(d.indices.all { it in 0 until d.positions.size / 3 })
    }

    @Test
    fun theFiguresMakeRoom() {
        val size = 40 to 20
        val at = apart(listOf(Offset(0f, 0f), Offset(10f, 5f), null, Offset(12f, 8f), Offset(200f, 0f)), List(5) { size })
        assertEquals(listOf(Offset(0f, 0f), Offset(10f, 20f), null, Offset(12f, 40f), Offset(200f, 0f)), at)
        // The last one is the highest: it stays, the others go under it.
        assertEquals(listOf(Offset(0f, 30f), Offset(0f, 10f)), apart(listOf(Offset(0f, 12f), Offset(0f, 10f)), List(2) { size }))
    }

    @Test
    fun theWeatherFallsAroundTheHome() {
        assertEquals(listOf(SkyKind.Clear, SkyKind.Clouds, SkyKind.Overcast, SkyKind.Fog, SkyKind.Rain, SkyKind.Snow, SkyKind.Snow, SkyKind.Rain), listOf<Long?>(null, 2, 3, 45, 63, 73, 86, 95).map(::skyKind))
        assertNull(fall(SkyKind.Fog, SkyRoom(20f, 20f, 11f)))
        val rain = assertNotNull(fall(SkyKind.Rain, SkyRoom(17f, 15f, 6f, 10f, 8f)))
        assertTrue((rain.positions.indices step 3).none { abs(rain.positions[it]) < 5 && abs(rain.positions[it + 2]) < 4 })
        // At noon, from the south: the front when the north is at the back.
        val sun = assertNotNull(sunFrom(SkyState(SkyKind.Clear, 40.0, 180.0), 0.0))
        assertTrue(sun[2] > 0.7f && abs(sun[0]) < 1e-3f && sun[1] > 0.6f)
        assertNull(sunFrom(SkyState(SkyKind.Clear, -5.0, 180.0), 0.0))
    }
}
