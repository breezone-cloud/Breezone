package com.breezone.app.ui.home3d

import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlin.random.Random

// The weather over the home, as on the web (`web/src/components/home3d/sky.ts`), but still.

/** [sun], [sky]: what is left of them. */
internal enum class SkyKind(val sun: Float, val sky: Float) {
    Clear(1f, 1f), Clouds(0.85f, 1.05f), Overcast(0.35f, 1.15f), Fog(0.15f, 1.25f), Rain(0.15f, 1.05f), Snow(0.3f, 1.35f),
}

internal data class SkyState(val kind: SkyKind, val elevation: Double, val azimuth: Double)

/** What a WMO weather code shows. */
internal fun skyKind(code: Long?): SkyKind {
    val c = code ?: 0
    return when {
        c == 0L -> SkyKind.Clear
        c <= 2 -> SkyKind.Clouds
        c == 3L -> SkyKind.Overcast
        c <= 48 -> SkyKind.Fog
        c == 85L || c == 86L || c in 71..77 -> SkyKind.Snow
        else -> SkyKind.Rain
    }
}

/** So low, its shadows still show the home. */
private const val LOWEST = 8.0

/** From where the sun shines, 1 away; [north]: clockwise from the back of what is seen. None once it is down. */
internal fun sunFrom(sky: SkyState, north: Double): FloatArray? {
    if (sky.elevation <= -1) return null
    val up = maxOf(LOWEST, sky.elevation) * PI / 180
    val a = (sky.azimuth + north) * PI / 180
    return floatArrayOf((sin(a) * cos(up)).toFloat(), sin(up).toFloat(), (-cos(a) * cos(up)).toFloat())
}

/** The sun of a style, out of the weather: to the left of the eye ([around], in radians from the front), so that the side looked at is lit. */
internal fun sunBeside(around: Float): FloatArray {
    val a = around - 0.7f
    return floatArrayOf(sin(a) * 15f, 18f, cos(a) * 15f)
}

/** Where it rains: around the middle, a hole ([dryW], [dryD]) where a home seen from inside stays dry. */
internal data class SkyRoom(val w: Float, val d: Float, val h: Float, val dryW: Float = 0f, val dryD: Float = 0f)

/** The drops of a rain or the flakes of a snow; null for the rest. */
internal fun fall(kind: SkyKind, room: SkyRoom): Dots? {
    val count = when (kind) {
        SkyKind.Rain -> min(1_800, (room.w * room.d * 2.2f).roundToInt())
        SkyKind.Snow -> min(1_300, (room.w * room.d * 1.6f).roundToInt())
        else -> return null
    }
    val rnd = Random(7)
    val at = ArrayList<FloatArray>(count)
    // As many as on the web, but those of the hole.
    repeat(count) {
        val x = (rnd.nextFloat() - 0.5f) * room.w
        val z = (rnd.nextFloat() - 0.5f) * room.d
        val y = rnd.nextFloat() * room.h - 0.2f
        if (abs(x) >= room.dryW / 2 || abs(z) >= room.dryD / 2) at += floatArrayOf(x, y, z)
    }
    return if (at.isEmpty()) null else billboards(at)
}
