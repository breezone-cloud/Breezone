package com.breezone.app.ui.home3d

import kotlin.math.abs
import kotlin.test.Test
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class EffectsTest {
    private fun part(vararg at: Float) = ScenePart(PartRole(), at, FloatArray(at.size), FloatArray(0), IntArray(0))

    /** How far two corners of a spot are. */
    private fun Dots.side(a: Int, b: Int) =
        kotlin.math.hypot(positions[3 * a] - positions[3 * b], positions[3 * a + 2] - positions[3 * b + 2])

    @Test
    fun theGlowOfACarTurnsWithIt() {
        // Two metres by four, along z, then turned by a quarter: along x.
        val straight = assertNotNull(chargeSpot(listOf(part(-1f, 0f, -2f, 1f, 1.5f, 2f)), 0.0))
        val turned = assertNotNull(chargeSpot(listOf(part(-2f, 0f, -1f, 2f, 1.5f, 1f)), 90.0))
        for (s in listOf(straight, turned)) {
            assertTrue(abs(s.side(0, 1) - 5.6f) < 1e-3f, "across")
            assertTrue(abs(s.side(0, 2) - 7.6f) < 1e-3f, "along")
            assertTrue(abs(s.positions[1] - 0.03f) < 1e-6f, "on the ground")
        }
        assertTrue(abs(turned.positions[0]) > abs(turned.positions[2]), "along x")
        assertNull(chargeSpot(emptyList(), 0.0))
    }

    @Test
    fun theAirStaysInTheSpaceItIsDrawnIn() {
        assertTrue(AIR.indices.all { it in 0 until AIR.positions.size / 3 })
        assertTrue(AIR.positions.size / 3 == AIR.uvs.size / 2 && AIR.positions.size == AIR.normals.size)
    }

    @Test
    fun theSunOfAStyleLightsTheSideLookedAt() {
        for (around in listOf(0f, 0.62f, 1.57f, 3.14f, -2f)) {
            val (x, y, z) = sunBeside(around)
            val facing = x * kotlin.math.sin(around) + z * kotlin.math.cos(around)
            assertTrue(y > 0 && facing / kotlin.math.sqrt(x * x + y * y + z * z) > 0.45f)
        }
    }
}
