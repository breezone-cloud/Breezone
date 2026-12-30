package com.breezone.app.ui.home3d

import com.breezone.app.data.HomePlan
import com.breezone.app.data.PlanBuilding
import com.breezone.app.data.PlanLevel
import com.breezone.app.data.PlanSite
import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class SceneFileTest {
    private fun shorts(vararg v: Int) = v.flatMap { listOf(it.toByte(), (it shr 8).toByte()) }
    private fun ints(vararg v: Int) = v.flatMap { i -> List(4) { (i shr (8 * it)).toByte() } }

    /** A triangle, as the web writes it: points on 16 bits, scaled and moved by their node. */
    private fun file(third: Int = 2): ByteArray {
        val points = shorts(0, 0, 0, 0, 32767, 0, 0, 0, 0, 0, -32767, 0)
        val normals = List(3) { listOf<Byte>(0, 127, 0, 0) }.flatten()
        val order = shorts(0, 1, third, 0)
        val data = points + normals + order
        val json = """{"asset":{"version":"2.0","extras":{"rooms":[{"id":"r","frame":"l","at":[1,2,3],"box":[0,0,4,4],"corners":true,"reach":9}]}},
            "nodes":[{"mesh":0,"translation":[1,0,0],"scale":[0.001,0.001,0.001],"extras":{"frame":"l","room":"r","cut":true,"grain":2,"part":"plain","cutaway":{"as":"up","out":[0,-1]}}}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0,"NORMAL":1},"indices":2}]}],
            "accessors":[{"bufferView":0,"componentType":5122,"count":3},{"bufferView":1,"componentType":5120,"count":3},{"bufferView":2,"componentType":5123,"count":3}],
            "bufferViews":[{"byteOffset":0,"byteLength":24,"byteStride":8},{"byteOffset":24,"byteLength":12,"byteStride":4},{"byteOffset":36,"byteLength":8}]}"""
            .encodeToByteArray().toList().let { it + List((4 - it.size % 4) % 4) { ' '.code.toByte() } }
        val whole = ints(0x46546c67, 2, 28 + json.size + data.size, json.size, 0x4e4f534a) + json + ints(data.size, 0x004e4942) + data
        return whole.toByteArray()
    }

    @Test
    fun theFileOfTheWebIsRead() {
        val part = readSceneFile(file()).parts.single()
        assertEquals(PartRole(frame = "l", room = "r", cut = true, grain = 2, part = "plain", cutaway = PartCutaway("up", listOf(0f, -1f))), part.role)
        assertEquals(1f, part.positions[0])
        assertTrue(part.positions.any { abs(it - 32.767f) < 1e-3f || abs(it + 32.767f) < 1e-3f }, part.positions.joinToString())
        assertContentEquals(floatArrayOf(0f, 1f, 0f), part.normals.copyOf(3))
        assertContentEquals(intArrayOf(0, 1, 2), part.indices)
        assertEquals(9f, readSceneFile(file()).places.rooms.single().reach)
    }

    @Test
    fun anImportedFloorOpensToShowItsInside() {
        fun shown(cut: Boolean, stands: Boolean) = listOf("whole", "up", "down").filter { PartCutaway(it).shows(cut, stands) }
        assertEquals(listOf("whole"), shown(cut = false, stands = false))
        assertEquals(listOf("whole"), shown(cut = false, stands = true))
        assertEquals(listOf("whole", "up"), shown(cut = true, stands = true))
        assertEquals(listOf("down"), shown(cut = true, stands = false))
    }

    @Test
    fun aDamagedFileIsRefused() {
        assertFailsWith<IllegalArgumentException> { readSceneFile(byteArrayOf()) }
        assertFailsWith<IllegalArgumentException> { readSceneFile(ByteArray(64)) }
        assertFailsWith<IllegalArgumentException> { readSceneFile(file().copyOf(file().size - 10)) }
        assertFailsWith<IllegalArgumentException> { readSceneFile(file(third = 7)) }
    }

    private val floors = listOf(SceneLevel("ss", -1, -2.4f, 2.2f), SceneLevel("rdc", 0, 0f, 2.5f), SceneLevel("et", 1, 2.75f, 2.4f))
    private val places = ScenePlaces(listOf(SceneBuilding("m", listOf(0f, 0f, 10f, 8f), 5f, -1, floors), SceneBuilding("a", listOf(0f, 0f, 5f, 4f), 2.5f, 0, listOf(SceneLevel("s")))))
    private val plan = HomePlan(
        PlanSite(30.0, 20.0),
        listOf(
            PlanBuilding("m", x = 4.0, y = 3.0, rot = 25.0, ground = 1, levels = floors.map { PlanLevel(it.id) }),
            PlanBuilding("a", x = 20.0, y = 5.0, levels = listOf(PlanLevel("s"))),
        ),
    )

    private fun shown(view: String) = HomeLayout(plan, places, view).let { l -> places.buildings.flatMap { b -> b.levels.filter { l.shows(b, it) }.map { it.id } } }

    @Test
    fun theLandOfAnImportedHomeShowsUnderAFloorButNotOverABasement() {
        fun ground(view: String, building: Int = 0) = HomeLayout(plan, places, view).groundOf(places.buildings[building])
        assertTrue(ground(SITE))
        assertTrue(ground("rdc"))
        assertTrue(ground("et"))
        assertTrue(ground("a", 1))
        assertFalse(ground("ss"))
        assertFalse(ground("m"), "spread out over its basement")
    }

    @Test
    fun eachViewShowsItsFloors() {
        assertEquals(listOf("rdc", "et", "s"), shown(SITE), "the basement is under the lawn")
        assertEquals(listOf("ss", "rdc", "et"), shown("m"))
        assertEquals(listOf("rdc"), shown("rdc"))
        assertEquals(listOf("rdc", "et"), shown("et"))
        assertEquals(listOf("ss"), shown("ss"))
    }

    @Test
    fun aTouchFindsThePlaceShown() {
        for (view in listOf(SITE, "m", "rdc")) {
            val layout = HomeLayout(plan, places, view)
            val (x, _, z) = layout.world("rdc", 3f, 0f, 2f)!!
            val (bx, bz) = layout.within(places.buildings[0], x, z)
            assertTrue(abs(bx - 3) < 1e-3 && abs(bz - 2) < 1e-3, "$view: $bx, $bz")
        }
        assertFalse(HomeLayout(plan, places, SITE).spread)
        assertNull(HomeLayout(plan, places, SITE).level)
    }
}
