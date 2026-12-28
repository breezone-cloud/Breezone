package com.breezone.app.data

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

class HomePlanTest {
    private val view = FzJson.decodeFromString(
        HomePlanView.serializer(),
        """{"revision": 3, "can_edit": false, "scene": {"model": "abc"}, "plan": {"version": 1, "site": {"w": 20, "d": 10, "north": 30, "items": []},
            "buildings": [{"id": "m", "name": "Maison", "x": 2, "y": 2, "rot": 0, "roof": "gable", "ground": 1, "levels": [
                {"id": "ss", "name": "Sous-sol", "h": 2.2, "slab": 0.2, "rooms": [], "openings": [], "items": []},
                {"id": "rdc", "name": "Rez-de-chaussée", "h": 2.5, "slab": 0.2, "rooms": [
                    {"id": "deck", "name": "Terrasse", "poly": [[0, -3], [8, -3], [8, 0.2], [0, 0.2]], "out": true, "cover": "none"},
                    {"id": "salon", "name": "Salon", "room_id": 4, "poly": [[0, 0], [4, 0], [4, 4], [0, 4]], "cover": "roof"},
                    {"id": "l", "name": "Cuisine", "poly": [[4, 0], [8, 0], [8, 2], [6, 2], [6, 4], [4, 4]], "cover": "roof"}],
                 "openings": [{"id": "w", "kind": "window", "axis": "x", "at": 0, "from": 1, "w": 2, "full": true}], "items": []}]}],
            "devices": [{"device_id": 12, "level": "rdc", "x": 1, "y": 1, "h": 2.4, "rot": 90, "look": "ceiling"}]}}""",
    )
    private val plan = view.plan!!
    private val floor = plan.level("rdc")!!

    @Test
    fun thePlanOfTheServerIsRead() {
        assertEquals("abc", view.scene?.model)
        assertEquals("rdc", plan.buildings.single().entrance?.id, "the floor on the ground, not the basement")
        assertEquals("m", plan.building("rdc")?.id)
        assertEquals(4L, floor.rooms[1].roomId)
        assertEquals(12L, plan.devices.single().deviceId)
    }

    @Test
    fun aPlaceIsInItsRoom() {
        assertEquals("salon", floor.roomAt(1.0, 1.0)?.id)
        assertEquals("l", floor.roomAt(5.0, 3.0)?.id)
        assertNull(floor.roomAt(7.0, 3.0), "outside the L")
        assertEquals("salon", floor.roomAt(1.0, 0.1)?.id, "indoors before the terrace under the wall")
        assertEquals("salon", floor.roomAt(1.0, -0.1)?.id, "on the outer face of a wall")
        assertEquals("deck", floor.roomAt(1.0, -2.0)?.id)
    }

    @Test
    fun aShutterTakesTheWindowBeside() {
        assertEquals("w", floor.openingNear(2.3, 0.2)?.id)
        assertNull(floor.openingNear(7.0, 3.0))
        assertEquals(0.0 to 2.15, floor.openings.single().let { it.bottomHeight to it.topHeight })
    }
}
