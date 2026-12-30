package com.breezone.app.ui.home3d

import com.breezone.app.data.DeviceView
import com.breezone.app.data.FzJson
import com.breezone.app.data.PlacedDevice
import com.breezone.app.data.PlanLevel
import com.breezone.app.data.PlanOpening
import com.breezone.app.data.TraitIds
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DeviceLookTest {
    private fun device(kind: String, trait: String, state: String = "{}", available: Boolean = true) =
        DeviceView(id = 1, kind = kind, traits = listOf(trait), available = available, state = FzJson.parseToJsonElement(state).jsonObject)

    private val at = PlacedDevice(1, "l", 2.0, 0.1, 2.4)

    @Test
    fun aLampLightsItsRoom() {
        val lit = liveLook(device("light", TraitIds.LIGHT, """{"on": true, "brightness": 50}"""), "pendant")
        assertEquals("pendant" to 0.5f, lit.look to lit.bright)
        assertNotNull(lampOf(lit, standOf(at, lit.look, PlanLevel("l"))))
        val off = liveLook(device("light", TraitIds.LIGHT, """{"on": false}"""), null)
        assertEquals("ceiling", off.look)
        assertNull(lampOf(off, standOf(at, off.look, PlanLevel("l"))))
        assertFalse(liveLook(device("light", TraitIds.LIGHT, """{"on": true}""", available = false), null).on, "not reached: not lit")
    }

    @Test
    fun aShutterFollowsItsWindow() {
        val live = liveLook(device("shutter", TraitIds.COVER_POSITION, """{"position": 30}"""), null)
        assertEquals("shutter" to 0.3f, live.look to live.open)
        val stand = standOf(at, live.look, PlanLevel("l", openings = listOf(PlanOpening("w", at = 0.0, from = 1.0, w = 1.6))))
        assertEquals(1.8f to 0f, stand.x to stand.z)
        assertEquals(Slats(1.6f, 0.9f, 2.15f), stand.open)
    }

    @Test
    fun aVentBlowsAsAnIndoorUnitDoes() {
        for (look in listOf("ac", "ac_vent", "ac_ceiling")) {
            val live = liveLook(device("climate.zone", TraitIds.CLIMATE_ZONE, """{"on": true, "mode": "cooling"}"""), look)
            assertEquals(look, live.look)
            assertTrue(live.blows && live.cool)
        }
    }

    @Test
    fun theAirAndTheLightGoWhereTheyAreAimed() {
        val zone = liveLook(device("climate.zone", TraitIds.CLIMATE_ZONE, """{"on": true}"""), "ac_ceiling")
        assertEquals(listOf(0f, 180f), zone.draughts.map { it.around })
        assertEquals(1, zone.copy(aim = "front").draughts.size)
        assertEquals(emptyList(), zone.copy(on = false).draughts)
        val lamp = liveLook(device("light", TraitIds.LIGHT, """{"on": true}"""), "wall_lamp")
        val stand = standOf(at.copy(rot = 90.0), lamp.look, PlanLevel("l"))
        assertNull(lampOf(lamp, stand)?.dir)
        assertEquals(listOf(0f, 1f, 0f), lampOf(lamp.copy(aim = "up"), stand)?.dir)
        assertEquals(-1f, lampOf(lamp.copy(aim = "front"), stand)!!.dir!![0], 0.001f)
        val hanging = SceneItem("i", "l", "r", lo = listOf(0f, 1.6f, 0f), hi = listOf(0.4f, 1.9f, 0.4f))
        assertNull(lampOf(lamp, hanging)?.dir)
        val down = lampOf(lamp.copy(aim = "down"), hanging)!!
        assertEquals(listOf(0f, -1f, 0f), down.dir)
        assertTrue(down.y < 1.6f && lampOf(lamp.copy(aim = "up"), hanging)!!.y > 1.9f, "it shines from the side it lights")
    }

    @Test
    fun anUnknownLookIsGuessedAgain() {
        assertEquals("plug", liveLook(device("switch.relay", TraitIds.SWITCH_RELAY, """{"on": true}"""), "hologram").look)
        assertTrue(liveLook(device("switch.relay", TraitIds.SWITCH_RELAY, """{"on": true}"""), "sprinkler").on)
    }
}
