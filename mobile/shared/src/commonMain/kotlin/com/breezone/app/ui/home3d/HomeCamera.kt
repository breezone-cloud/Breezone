package com.breezone.app.ui.home3d

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.calculatePan
import androidx.compose.foundation.gestures.calculateZoom
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChanged
import androidx.compose.ui.unit.IntSize
import io.github.erkko68.filament.compose.scene.CameraState
import io.github.erkko68.filament.compose.scene.Exposure
import io.github.erkko68.filament.compose.scene.Projection
import io.github.erkko68.filament.compose.scene.rememberCameraState
import io.github.erkko68.filament.compose.scene.Position
import kotlin.math.PI
import kotlin.math.atan
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

private const val FOV = 32.0
private const val AROUND = 0.62f

/** Where the camera looks: at a point, from a distance, turned around it and leaning from the top. */
internal data class Aim(val x: Float, val y: Float, val z: Float, val far: Float, val around: Float, val polar: Float)

/** What a view shows whole: a ball, seen from an angle. */
internal data class Framing(val x: Float, val y: Float, val z: Float, val radius: Float, val polar: Float)

/** The camera of the home, turned with a finger, moved and brought closer with two. */
@Stable
internal class HomeCamera(val state: CameraState) {
    private var aim = Aim(0f, 0f, 0f, 30f, AROUND, 0.9f)
    private var framing: Framing? = null
    private var size = IntSize.Zero
    /** Turned by hand: a new size of the view leaves it as it is. */
    private var turned = false

    private fun put(to: Aim) {
        aim = to
        state.target = Position(to.x, to.y, to.z)
        state.eye = Position(
            to.x + to.far * sin(to.polar) * sin(to.around),
            to.y + to.far * cos(to.polar),
            to.z + to.far * sin(to.polar) * cos(to.around),
        )
    }

    private fun aimOf(f: Framing): Aim {
        val aspect = if (size.height > 0) size.width.toFloat() / size.height else 1f
        val half = atan(tan(FOV * PI / 360) * min(1.0, aspect * 0.92)).toFloat()
        return Aim(f.x, f.y, f.z, f.radius / sin(half) * 0.93f, AROUND, f.polar)
    }

    fun resized(to: IntSize) {
        size = to
        framing?.takeIf { !turned }?.let { put(aimOf(it)) }
    }

    /** Goes to a view, at once the first time. */
    suspend fun show(f: Framing) {
        val first = framing == null
        framing = f
        turned = false
        val to = aimOf(f)
        if (first || size == IntSize.Zero) return put(to)
        val from = aim
        Animatable(0f).animateTo(1f, tween(500)) {
            fun mix(a: Float, b: Float) = a + (b - a) * value
            put(Aim(mix(from.x, to.x), mix(from.y, to.y), mix(from.z, to.z), mix(from.far, to.far), mix(from.around, to.around), mix(from.polar, to.polar)))
        }
    }

    fun turn(by: Offset) {
        val h = size.height.coerceAtLeast(1)
        turned = true
        put(aim.copy(around = aim.around - 2 * PI.toFloat() * by.x / h, polar = (aim.polar - 2 * PI.toFloat() * by.y / h).coerceIn(0.02f, 1.45f)))
    }

    fun zoom(by: Float) {
        turned = true
        put(aim.copy(far = (aim.far / by).coerceIn(2f, 250f)))
    }

    /** Along the ground. */
    fun move(by: Offset) {
        val k = 2 * aim.far * tan(FOV * PI / 360).toFloat() / size.height.coerceAtLeast(1)
        val (dx, dz) = -by.x * k to -by.y * k / cos(aim.polar).coerceAtLeast(0.3f)
        turned = true
        put(aim.copy(x = aim.x + dx * cos(aim.around) + dz * sin(aim.around), z = aim.z - dx * sin(aim.around) + dz * cos(aim.around)))
    }

    /** Where a point of the view is on the screen, null behind the eye. */
    fun project(p: Triple<Float, Float, Float>): Offset? {
        if (size.width == 0 || size.height == 0) return null
        val t = tan(FOV * PI / 360).toFloat()
        val (eye, target) = state.eye to state.target
        fun unit(x: Float, y: Float, z: Float) = sqrt(x * x + y * y + z * z).let { Triple(x / it, y / it, z / it) }
        val (fx, fy, fz) = unit(target.x - eye.x, target.y - eye.y, target.z - eye.z)
        val (rx, _, rz) = unit(-fz, 0f, fx)
        val (ux, uy, uz) = Triple(-rz * fy, rz * fx - rx * fz, rx * fy)
        val (dx, dy, dz) = Triple(p.first - eye.x, p.second - eye.y, p.third - eye.z)
        val deep = dx * fx + dy * fy + dz * fz
        if (deep < 0.3f) return null
        val x = (dx * rx + dz * rz) / deep / (t * size.width / size.height)
        val y = (dx * ux + dy * uy + dz * uz) / deep / t
        return Offset((x + 1) / 2 * size.width, (1 - y) / 2 * size.height)
    }

    /** Where a point of the screen meets a height, null when it looks over it. */
    fun meet(at: Offset, height: Float): Position? {
        if (size.width == 0 || size.height == 0) return null
        val t = tan(FOV * PI / 360).toFloat()
        val sx = (2 * at.x / size.width - 1) * t * size.width / size.height
        val sy = (1 - 2 * at.y / size.height) * t
        val (eye, target) = state.eye to state.target
        fun unit(x: Float, y: Float, z: Float) = sqrt(x * x + y * y + z * z).let { Triple(x / it, y / it, z / it) }
        val (fx, fy, fz) = unit(target.x - eye.x, target.y - eye.y, target.z - eye.z)
        val (rx, _, rz) = unit(-fz, 0f, fx)
        val (ux, uy, uz) = Triple(-rz * fy, rz * fx - rx * fz, rx * fy)
        val dy = fy + sy * uy
        if (dy >= -1e-4f) return null
        val far = (height - eye.y) / dy
        return Position(eye.x + far * (fx + sx * rx + sy * ux), height, eye.z + far * (fz + sx * rz + sy * uz))
    }
}

/** The exposure factor of the renderer is 1 with it: the lights are said as the web says them. */
private val PLAIN = Exposure(aperture = 1f, shutterSpeed = 1.2f, sensitivity = 100f)

@Composable
internal fun rememberHomeCamera(): HomeCamera {
    val state = rememberCameraState(initialProjection = Projection.Perspective(FOV, 0.3, 400.0), initialExposure = PLAIN)
    return remember(state) { HomeCamera(state) }
}

internal fun Modifier.turns(camera: HomeCamera, onTap: (Offset) -> Unit) = pointerInput(camera, onTap) {
    awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false)
        // On a label: it takes the tap, but the home still turns from there.
        val taken = down.isConsumed
        var dragged = false
        var travelled = Offset.Zero
        while (true) {
            val event = awaitPointerEvent()
            val fingers = event.changes.count { it.pressed }
            if (fingers == 0) break
            val pan = event.calculatePan()
            travelled += pan
            if (!dragged && fingers == 1 && travelled.getDistance() < viewConfiguration.touchSlop) continue
            dragged = true
            if (fingers == 1) camera.turn(pan) else {
                camera.zoom(event.calculateZoom())
                camera.move(pan)
            }
            event.changes.forEach { if (it.positionChanged()) it.consume() }
        }
        if (!dragged && !taken) onTap(down.position)
    }
}
