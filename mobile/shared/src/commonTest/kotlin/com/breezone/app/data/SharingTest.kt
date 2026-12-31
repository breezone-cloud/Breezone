package com.breezone.app.data

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotSame
import kotlin.test.assertSame
import kotlin.test.assertTrue

/** A new reading keeps the objects that did not change: the cards drawn from them are left as they are. */
class SharingTest {
    private fun lamp(id: Long, on: Boolean) =
        DeviceView(id = id, sourceId = 1, traits = listOf(TraitIds.LIGHT), state = JsonObject(mapOf("on" to JsonPrimitive(on))))

    @Test
    fun onlyTheDeviceThatChangedIsNew() {
        val before = ServerDevices(devices = listOf(lamp(1, true), lamp(2, true)), rooms = listOf(Room(1, "Salon")), loaded = true)
        val read = ServerDevices(devices = listOf(lamp(1, true), lamp(2, false)), rooms = listOf(Room(1, "Salon")), loaded = true)
        val after = read.sharing(before)
        assertEquals(read, after)
        assertSame(before.devices[0], after.devices[0])
        assertNotSame(before.devices[1], after.devices[1])
        assertSame(before.rooms, after.rooms)
    }

    @Test
    fun theSameReadingGivesTheSameList() {
        val before = listOf(lamp(1, true), lamp(2, true))
        assertSame(before, listOf(lamp(1, true), lamp(2, true)).sharing(before, { it.id }))
    }

    @Test
    fun anotherOrderARemovalAndAnAdditionAreKept() {
        val before = listOf(lamp(1, true), lamp(2, true))
        assertEquals(listOf(2L, 1L), listOf(lamp(2, true), lamp(1, true)).sharing(before, { it.id }).map { it.id })
        assertEquals(listOf(2L), listOf(lamp(2, true)).sharing(before, { it.id }).map { it.id })
        assertEquals(listOf(1L, 2L, 3L), (before + lamp(3, true)).sharing(before, { it.id }).map { it.id })
        assertTrue(emptyList<DeviceView>().sharing(before, { it.id }).isEmpty())
    }

    @Test
    fun aZoneStaysWhenOnlyItsInstallationChanged() {
        fun state(latency: Long, temp: Double) = ServerState(
            ServerAccount("s", "http://192.168.1.2", "Serveur", "admin"),
            installations = listOf(
                Installation(
                    id = 1, name = "Maison", connection = Connection("online", latencyMs = latency),
                    zones = listOf(Zone(1, 1, 1, "Salon", roomTemp = 20.0), Zone(1, 1, 2, "Chambre", roomTemp = temp)),
                ),
            ),
        )
        val before = state(10, 19.0)
        val zones = state(20, 19.5).sharing(before).installations.single().zones
        assertSame(before.installations.single().zones[0], zones[0])
        assertEquals(19.5, zones[1].roomTemp)
        assertSame(before.installations.single().zones, state(20, 19.0).sharing(before).installations.single().zones)
    }

    @Test
    fun theStateIsDecodedOncePerDeviceAndTrait() {
        val on = lamp(1, true)
        assertSame(on.stateAs(LightState.serializer()), on.stateAs(LightState.serializer()))
        val off = on.copy(state = JsonObject(mapOf("on" to JsonPrimitive(false))))
        assertFalse(off.stateAs(LightState.serializer())!!.on == true, "a copy with another state does not keep the former one")
        assertEquals(on, lamp(1, true), "what is decoded does not count in the comparison")
    }
}
