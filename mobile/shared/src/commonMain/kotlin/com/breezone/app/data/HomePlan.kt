package com.breezone.app.data

import kotlinx.serialization.Serializable
import kotlin.math.hypot

/** The plan of the home (`GET /api/home/plan`), drawn on the web; only the devices this user sees are in it. */
@Serializable
data class HomePlanView(
    val plan: HomePlan? = null,
    val scene: HomeSceneRef? = null,
)

/** The home in one 3D file, made by the web: the id of the file changes with what it shows. */
@Serializable
data class HomeSceneRef(val model: String)

@Serializable
data class HomePlan(
    val site: PlanSite = PlanSite(),
    val buildings: List<PlanBuilding> = emptyList(),
    val devices: List<PlacedDevice> = emptyList(),
) {
    fun building(id: String?) = buildings.firstOrNull { b -> b.id == id || b.levels.any { it.id == id } }
    fun level(id: String?) = buildings.firstNotNullOfOrNull { b -> b.levels.firstOrNull { it.id == id } }
}

/** The land: its size (m), and where its north is (degrees from the back). */
@Serializable
data class PlanSite(val w: Double = 0.0, val d: Double = 0.0, val north: Double = 0.0, val items: List<PlanItem> = emptyList())

@Serializable
data class PlanBuilding(
    val id: String,
    val name: String = "",
    val x: Double = 0.0,
    val y: Double = 0.0,
    val rot: Double = 0.0,
    /** The floor on the ground, in [levels], which go from the lowest to the highest. */
    val ground: Int = 0,
    val levels: List<PlanLevel> = emptyList(),
) {
    val entrance get() = levels.getOrNull(ground) ?: levels.firstOrNull()
}

@Serializable
data class PlanLevel(
    val id: String,
    val name: String = "",
    val h: Double = 2.5,
    val rooms: List<PlanRoom> = emptyList(),
    val openings: List<PlanOpening> = emptyList(),
    val items: List<PlanItem> = emptyList(),
) {
    /** The room at a point: an indoor one first, else the one beside when the point is on a wall. */
    fun roomAt(x: Double, y: Double): PlanRoom? {
        fun indoors(dx: Double, dy: Double) = rooms.firstOrNull { !it.out && it.holds(x + dx, y + dy) }
        return indoors(0.0, 0.0)
            ?: AROUND.firstNotNullOfOrNull { (dx, dy) -> indoors(dx, dy) }
            ?: rooms.firstOrNull { it.holds(x, y) }
    }

    fun openingNear(x: Double, y: Double): PlanOpening? =
        openings.filter { it.kind != "gap" }.map { it to hypot(it.x - x, it.y - y) }.filter { it.second < 1.5 }.minByOrNull { it.second }?.first
}

private val AROUND = listOf(0.0 to 0.25, 0.0 to -0.25, 0.25 to 0.0, -0.25 to 0.0)

@Serializable
data class PlanRoom(
    val id: String,
    val name: String = "",
    val roomId: Long? = null,
    val poly: List<List<Double>> = emptyList(),
    /** Without walls: a terrace, a garden. */
    val out: Boolean = false,
) {
    fun holds(x: Double, y: Double): Boolean {
        var inside = false
        var j = poly.lastIndex
        for (i in poly.indices) {
            val (xi, yi) = poly[i]
            val (xj, yj) = poly[j]
            if ((yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi) inside = !inside
            j = i
        }
        return inside
    }
}

@Serializable
data class PlanOpening(
    val id: String = "",
    val kind: String = "window",
    /** "x": its wall goes from left to right, "y": from back to front. */
    val axis: String = "x",
    val at: Double = 0.0,
    val from: Double = 0.0,
    val w: Double = 1.0,
    val full: Boolean = false,
    val sill: Double? = null,
    val top: Double? = null,
    val off: Double? = null,
) {
    val across get() = axis == "x"
    val x get() = if (across) from + w / 2 else at
    val y get() = if (across) at else from + w / 2
    val bottomHeight get() = if (kind == "window") sill ?: if (full) 0.0 else 0.9 else 0.0
    val topHeight get() = top ?: if (kind == "window") 2.15 else 2.1
}

/** A piece of furniture; [deviceId]: the device it is, a lamp or the charger of a car. */
@Serializable
data class PlanItem(
    val id: String,
    val kind: String = "",
    val x: Double = 0.0,
    val y: Double = 0.0,
    val rot: Double = 0.0,
    val deviceId: Long? = null,
    /** Where the light of this lamp goes; none: all around. */
    val aim: String? = null,
)

/** Where a device is: [h] metres over its floor, or over the land without a [level]. */
@Serializable
data class PlacedDevice(
    val deviceId: Long,
    val level: String? = null,
    val x: Double = 0.0,
    val y: Double = 0.0,
    val h: Double = 0.0,
    val rot: Double = 0.0,
    val look: String? = null,
    /** Where its air or its light goes; none: as its look does by itself. */
    val aim: String? = null,
)
