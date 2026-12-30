package com.breezone.app.ui.home3d

import com.breezone.app.data.ChargerShown
import com.breezone.app.data.ClimateHeaterMode
import com.breezone.app.data.ClimateHeaterState
import com.breezone.app.data.DeviceView
import com.breezone.app.data.EvChargerState
import com.breezone.app.data.FzJson
import com.breezone.app.data.LightState
import com.breezone.app.data.PlacedDevice
import com.breezone.app.data.PlanLevel
import com.breezone.app.data.TraitIds
import com.breezone.app.data.shown
import com.breezone.app.ui.home.DeviceKind
import com.breezone.app.ui.home.deviceKind
import com.breezone.app.ui.screens.glow
import androidx.compose.ui.graphics.Color
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.max
import kotlin.math.sin

// What a device looks like and shows in the home, as on the web (`looks.ts` and `models.ts` of
// web/src/components/home3d). The models themselves come from there: files/home3d/devices.glb.

private val LIGHTS = setOf("ceiling", "pendant", "floor_lamp", "table_lamp", "strip", "wall_lamp", "garden_lamp")
private val OTHERS = setOf(
    "ac", "ac_vent", "ac_ceiling", "radiator", "towel_rail", "stove", "stove_insert", "thermostat", "shutter", "tv", "speaker", "robot", "camera", "charger", "leak",
    "smoke", "sensor", "plug", "vent", "cabinet", "sprinkler",
)

internal val DeviceView.isLamp get() = hasTrait("light") || isLampPlug

/** What a device looks like when nobody chose it. */
internal fun guessLook(d: DeviceView): String = when {
    d.deviceKind in COVERS -> "shutter"
    d.hasTrait("light") -> "ceiling"
    d.isLampPlug -> "table_lamp"
    d.hasTrait("vacuum") -> "robot"
    d.hasTrait("sensor.leak") -> "leak"
    d.hasTrait("sensor.smoke") -> "smoke"
    else -> when (d.deviceKind) {
        DeviceKind.Climate -> if (d.has(TraitIds.CLIMATE_HEATER)) "radiator" else if (d.source == "hoben") "stove" else "ac"
        DeviceKind.Tv -> "tv"
        DeviceKind.Speaker -> "speaker"
        DeviceKind.Camera -> "camera"
        DeviceKind.Charger -> "charger"
        DeviceKind.Ventilation, DeviceKind.RoomAir -> "vent"
        DeviceKind.Solar, DeviceKind.Battery, DeviceKind.Energy -> "cabinet"
        DeviceKind.Sensor -> "sensor"
        else -> "plug"
    }
}

internal val COVERS = setOf(DeviceKind.Shutter, DeviceKind.Window, DeviceKind.Door)

internal val COOL = Color(0xFF6CC4FF)
internal val HEAT = Color(0xFFFF9A55)
private val WARM = Color(0xFFFFD59A)
private val ALERT = Color(0xFFFF4D4D)
private val ON = Color(0xFF5FD0C3)
private val SCREEN = Color(0xFF4F7DFF)

/** What a device shows now. */
internal data class LiveLook(
    val look: String,
    val on: Boolean = false,
    /** Lights: 0 to 1. */
    val bright: Float = 1f,
    val color: Color = WARM,
    val cool: Boolean = false,
    /** Openings: 0 closed, 1 open. */
    val open: Float = 1f,
    val alert: Boolean = false,
    val charge: ChargerShown? = null,
    val aim: String? = null,
) {
    val light get() = look in LIGHTS
    val blows get() = look.startsWith("ac") && on
    val tone get() = if (cool) COOL else HEAT
}

internal fun liveLook(d: DeviceView, chosen: String?): LiveLook {
    fun flag(name: String) = d.state?.get(name)?.let { runCatching { it.jsonPrimitive.booleanOrNull }.getOrNull() }
    fun word(name: String) = d.state?.get(name)?.let { runCatching { it.jsonPrimitive.contentOrNull }.getOrNull() }
    fun number(name: String) = d.state?.get(name)?.let { runCatching { it.jsonPrimitive.doubleOrNull }.getOrNull() }

    val look = chosen?.takeIf { it in LIGHTS || it in OTHERS } ?: guessLook(d)
    if (!d.available) return LiveLook(look)
    val alert = flag("leak") == true || flag("smoke") == true
    val charge = if (d.hasTrait("ev.charger")) d.stateAs(EvChargerState.serializer())?.shown else null
    val on = flag("on") == true && flag("reachable") != false
    return when {
        d.deviceKind in COVERS -> ((number("position") ?: 100.0) / 100).toFloat().let { LiveLook(look, on = it > 0, open = it) }
        d.isLamp -> LiveLook(
            look, on,
            bright = max(5.0, number("brightness") ?: 100.0).toFloat() / 100,
            color = d.stateAs(LightState.serializer())?.glow(WARM) ?: WARM,
        )
        d.deviceKind == DeviceKind.Climate -> LiveLook(
            look,
            on = if (d.has(TraitIds.CLIMATE_HEATER)) d.stateAs(ClimateHeaterState.serializer())?.mode.let { it != null && it != ClimateHeaterMode.Off } else on,
            cool = word("mode") in setOf("cooling", "dry"),
        )
        else -> LiveLook(
            look,
            on = flag("on")?.let { on } ?: (alert || listOf("playing", "motion", "presence", "open", "boost").any { flag(it) == true } || word("status") == "cleaning" || charge == ChargerShown.Charging),
            alert = alert,
            charge = charge,
        )
    }
}

/** How a cloud of [AIR], which goes to the front and falls, is turned: around, then down; [flat]: how far it goes aside. */
internal data class Draught(val around: Float, val falls: Boolean = false, val flat: Float = 1f)

internal val LiveLook.draughts: List<Draught>
    get() = when {
        !blows -> emptyList()
        aim == "down" -> listOf(Draught(0f, true, 0.2f), Draught(180f, true, 0.2f))
        look == "ac_ceiling" -> listOfNotNull(Draught(0f, true), Draught(180f, true).takeIf { aim != "front" })
        else -> listOf(Draught(when (aim) { "left" -> -57f; "right" -> 57f; else -> 0f }))
    }

/** What a car shows of its charger; nothing while it is not plugged in. */
internal val ChargerShown.tint: Color?
    get() = when (this) {
        ChargerShown.Charging -> Color(0xFF5BE08A)
        ChargerShown.Plugged -> Color(0xFFFFB84D)
        ChargerShown.Paused -> Color(0xFF9D8CFF)
        ChargerShown.Fault -> ALERT
        ChargerShown.Available -> null
    }

/** The light of a part of a model: its colour and its force; null: none. */
internal fun LiveLook.shineOf(part: String?): Pair<Color, Float>? = when (part) {
    "glow" -> when {
        light -> if (on) color to 0.6f + bright / 0.6f else null
        alert -> ALERT to 1.2f
        on -> ON to 1.2f
        else -> null
    }
    "screen" -> if (on) SCREEN to 1.3f else null
    "fire" -> Color(0xFFFF7A1F) to 0.45f
    "led" -> when {
        !on -> null
        look.startsWith("stove") -> Color(0xFFFF6A1A) to 0.7f
        look == "charger" -> Color(0xFF5BE08A) to 2f
        else -> tone to 2f
    }
    else -> null
}

/** The light a device gives in its room: where from, in the frame of its floor, its colour, its force and where to (none: all around). */
internal data class Lamp(val x: Float, val y: Float, val z: Float, val color: Color, val force: Float, val dir: List<Float>? = null)

/** Where a device stands, in the frame of its floor; [open]: the opening a shutter closes. */
internal data class Stand(val x: Float, val y: Float, val z: Float, val rot: Float, val rise: Float, val open: Slats? = null)
internal data class Slats(val w: Float, val bottom: Float, val top: Float)

/** Under the floors, the ground of the land and of the terraces. */
private const val STEP = 0.17f

internal fun standOf(p: PlacedDevice, look: String, level: PlanLevel?): Stand {
    val ceiling = (level?.h ?: 2.5).toFloat()
    val outside = level == null || level.roomAt(p.x, p.y)?.out == true
    val down = if (outside) STEP else 0f
    if (look == "shutter" && level != null) {
        val o = level.openingNear(p.x, p.y)
        val off = o?.off ?: 0.0
        val slats = if (o == null) Slats(1.2f, 0.9f, 2.15f) else Slats(o.w.toFloat(), o.bottomHeight.toFloat(), o.topHeight.toFloat())
        val x = if (o == null) p.x else if (o.across) o.x else o.x + off
        val z = if (o == null) p.y else if (o.across) o.y + off else o.y
        return Stand(x.toFloat(), -down, z.toFloat(), if (o == null) p.rot.toFloat() else if (o.across) 0f else 90f, 0f, slats)
    }
    val slats = if (look == "shutter") Slats(1.2f, 0.9f, 2.15f) else null
    return Stand(p.x.toFloat(), p.h.toFloat() - down, p.y.toFloat(), p.rot.toFloat(), ceiling - p.h.toFloat(), slats)
}

internal fun lampOf(live: LiveLook, at: Stand): Lamp? {
    if (!live.on) return null
    fun from(y: Float, z: Float): Triple<Float, Float, Float> {
        val a = -at.rot * PI.toFloat() / 180
        return Triple(at.x + z * sin(a), at.y + y, at.z + z * cos(a))
    }
    val (y, z, color, force) = when {
        live.light -> Shine(when (live.look) { "floor_lamp" -> 1.45f; "garden_lamp" -> 0.55f; else -> -0.12f }, 0f, live.color, live.bright * 1.5f)
        live.look == "tv" -> Shine(0.4f, 0.5f, SCREEN, 0.55f)
        live.look == "stove" -> Shine(0.62f, 0.5f, Color(0xFFFF8A3C), 0.3f)
        live.look == "stove_insert" -> Shine(0.3f, 0.5f, Color(0xFFFF8A3C), 0.3f)
        else -> return null
    }
    val (px, py, pz) = from(y, z)
    val a = -at.rot * PI.toFloat() / 180
    val dir = if (!live.light) null else when (live.aim) {
        "down" -> listOf(0f, -1f, 0f)
        "up" -> listOf(0f, 1f, 0f)
        "front" -> listOf(sin(a), 0f, cos(a))
        else -> null
    }
    return Lamp(px, py, pz, color, force, dir)
}

private data class Shine(val y: Float, val z: Float, val color: Color, val force: Float)

/** A piece of furniture that is a lamp shines from its shade: under it when it hangs. */
internal fun lampOf(live: LiveLook, item: SceneItem): Lamp? {
    if (!live.light && !live.on || !live.on) return null
    val y = if (item.lo[1] > 1 && live.aim != "up") item.lo[1] - 0.05f else item.hi[1] + 0.05f
    val dir = when (live.aim) {
        "down" -> listOf(0f, -1f, 0f)
        "up" -> listOf(0f, 1f, 0f)
        else -> null
    }
    return Lamp((item.lo[0] + item.hi[0]) / 2, y, (item.lo[2] + item.hi[2]) / 2, live.color, live.bright * 1.5f, dir)
}
