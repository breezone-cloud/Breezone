package com.breezone.app.ui.home3d

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin
import kotlin.random.Random

/** Flat dots: four points each, their place on it in [uvs]. */
internal class Dots(val positions: FloatArray, val normals: FloatArray, val uvs: FloatArray, val indices: IntArray)

private const val PUFFS = 110

/** What the air of an indoor unit is drawn from: see `air.mat` for what a point holds. */
internal val AIR: Dots by lazy { airOver(0.85f) }

/** That of a vent, which is narrower. */
internal val VENT_AIR: Dots by lazy { airOver(0.4f) }

private fun airOver(width: Float): Dots {
    val rnd = Random(11)
    val positions = FloatArray(PUFFS * 12 + 6)
    val uvs = FloatArray(PUFFS * 8 + 4)
    val indices = IntArray(PUFFS * 6 + 3)
    for (i in 0 until PUFFS) {
        val seed = floatArrayOf((rnd.nextFloat() - 0.5f) * width, rnd.nextFloat(), 0f)
        for (corner in 0..3) {
            seed.copyInto(positions, (4 * i + corner) * 3)
            uvs[(4 * i + corner) * 2] = (corner % 2).toFloat()
            uvs[(4 * i + corner) * 2 + 1] = (corner / 2).toFloat()
        }
        for ((k, corner) in CORNERS.withIndex()) indices[6 * i + k] = 4 * i + corner
    }
    // A triangle without a surface, as wide as the air goes: the renderer hides what it finds out of sight.
    floatArrayOf(-0.75f, -1.8f, 0f, 0.75f, 1f, 1.95f).copyInto(positions, PUFFS * 12)
    val end = PUFFS * 4
    intArrayOf(end, end + 1, end + 1).copyInto(indices, PUFFS * 6)
    return Dots(positions, upward(PUFFS * 4 + 2), uvs, indices)
}

private val CORNERS = intArrayOf(0, 2, 1, 1, 2, 3)

internal fun upward(count: Int) = FloatArray(count * 3) { if (it % 3 == 1) 1f else 0f }

/** Dots that turn to the eye by themselves (`drop.mat`): each holds its middle, and its corners in its uv. */
internal fun billboards(at: List<FloatArray>): Dots {
    val positions = FloatArray(at.size * 12)
    val uvs = FloatArray(at.size * 8)
    val indices = IntArray(at.size * 6)
    at.forEachIndexed { i, p ->
        for (corner in 0..3) {
            p.copyInto(positions, (4 * i + corner) * 3)
            uvs[(4 * i + corner) * 2] = (corner % 2).toFloat()
            uvs[(4 * i + corner) * 2 + 1] = (corner / 2).toFloat()
        }
        for ((k, corner) in CORNERS.withIndex()) indices[6 * i + k] = 4 * i + corner
    }
    return Dots(positions, upward(at.size * 4), uvs, indices)
}

/** On the ground around the car made of these [parts], turned by [rot] degrees: what its charger does (`showCharge` in `house.ts`). */
internal fun chargeSpot(parts: List<ScenePart>, rot: Double): Dots? {
    val a = (rot * PI / 180).toFloat()
    val (c, s) = cos(a) to sin(a)
    val lo = floatArrayOf(Float.MAX_VALUE, Float.MAX_VALUE, Float.MAX_VALUE)
    val hi = floatArrayOf(-Float.MAX_VALUE, -Float.MAX_VALUE, -Float.MAX_VALUE)
    for (p in parts) for (i in p.positions.indices step 3) {
        val (x, y, z) = Triple(p.positions[i], p.positions[i + 1], p.positions[i + 2])
        val own = floatArrayOf(x * c + z * s, y, -x * s + z * c)
        for (k in 0..2) {
            lo[k] = minOf(lo[k], own[k])
            hi[k] = maxOf(hi[k], own[k])
        }
    }
    if (lo[0] > hi[0]) return null
    val (mx, mz) = (lo[0] + hi[0]) / 2 to (lo[2] + hi[2]) / 2
    val (w, d) = (hi[0] - lo[0]) * 1.3f + 0.2f to (hi[2] - lo[2]) * 0.9f + 0.2f
    val positions = FloatArray(12)
    for (corner in 0..3) {
        val x = mx + if (corner % 2 == 0) -w else w
        val z = mz + if (corner / 2 == 0) -d else d
        floatArrayOf(x * c - z * s, lo[1] + 0.03f, x * s + z * c).copyInto(positions, corner * 3)
    }
    return Dots(positions, upward(4), floatArrayOf(0f, 0f, 1f, 0f, 0f, 1f, 1f, 1f), CORNERS)
}
