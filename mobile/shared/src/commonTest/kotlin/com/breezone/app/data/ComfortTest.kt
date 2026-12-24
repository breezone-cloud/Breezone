package com.breezone.app.data

import com.breezone.app.ui.screens.daysRange
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class ComfortTest {
    @Test
    fun aProfileIsReadAndWrittenBackAsItWas() {
        val json = """{"id":3,"name":"Absent","color":"#38bdf8","mode":null,"heat":12.0,"cool":"off","heater":"frost",
            "rooms":[{"room_id":4,"leave":true},{"room_id":5,"heat":18.5}],"automations":[{"id":1,"name":"Maison vide"}],"scenes":[]}"""
        val p = FzJson.decodeFromString<ComfortProfile>(json)
        assertEquals(JsonPrimitive("off"), p.cool)
        val written = FzJson.encodeToJsonElement(ComfortProfileWrite.serializer(), p.write).jsonObject
        assertEquals(setOf("name", "color", "heat", "cool", "heater", "rooms"), written.keys)
        assertEquals(FzJson.parseToJsonElement("""[{"room_id":4,"leave":true},{"room_id":5,"heat":18.5}]"""), written["rooms"])
    }

    @Test
    fun aProfileThatSetsNothingIsSeen() {
        assertFalse(ComfortProfileWrite("Vide").setsSomething)
        assertFalse(ComfortProfileWrite("Vide", rooms = listOf(ComfortRoom(1, leave = true))).setsSomething)
        assertTrue(ComfortProfileWrite("Mode", mode = "cool").setsSomething)
        assertTrue(ComfortProfileWrite("Pièce", rooms = listOf(ComfortRoom(1, heater = "eco"))).setsSomething)
    }

    @Test
    fun aSceneKeepsItsProfile() {
        val routine = FzJson.decodeFromString<Routine>("""{"id":3,"name":"Je pars","actions":[{"comfort":{"profile_id":2,"room_id":null}}]}""")
        val action = routine.actions.single()
        assertTrue(action.isServers)
        assertFalse(action.isDevice)
        assertEquals("""{"comfort":{"profile_id":2}}""", FzJson.encodeToString(Action.serializer(), action))
    }

    @Test
    fun theStretchOfNowIsTheOneThatSetsSomething() {
        val eco = ComfortEffect(ComfortEffectMode.Comfort, 2)
        val view = DeviceComfort(days = listOf(ComfortDay("2026-12-22", segments = listOf(ComfortSegment(0, 100), ComfortSegment(100, 200, eco, 7)))))
        assertNull(view.at(50))
        assertEquals(7L, view.at(100)?.automationId)
        assertNull(view.at(200))
    }

    @Test
    fun theDevicesOfAnotherInstallationAreNotSet() {
        fun zone(id: Long, inst: Long?) = DeviceView(id = id, installationId = inst, traits = listOf(TraitIds.CLIMATE_ZONE), state = buildJsonObject { put("mode", "cooling") })
        val homes = listOf(Installation(id = 1, name = "Annecy"), Installation(id = 2, name = "Lyon", access = "node"))
        val mine = comfortDevices(listOf(zone(10, 1), zone(20, 2), zone(30, null), DeviceView(id = 40, traits = listOf(TraitIds.LIGHT))), homes)
        assertEquals(listOf(10L, 30L), mine.map { it.id })
        assertTrue(comfortColumns(mine, homes).cools)
        assertFalse(comfortColumns(mine, homes).heaters)
    }

    @Test
    fun daysThatFollowEachOtherAreARange() {
        val names = listOf("Lun", "Mar", "Mer", "Jeu", "Ven", "Sam", "Dim")
        assertEquals("Lun – Ven", daysRange(listOf(1, 2, 3, 4, 5), names))
        assertEquals("Sam, Dim", daysRange(listOf(7, 6), names))
        assertEquals("Lun, Mer, Ven", daysRange(listOf(1, 3, 5), names))
    }
}
