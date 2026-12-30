package com.breezone.app.ui.home3d

import com.breezone.app.data.HomePlan
import com.breezone.app.data.PlanBuilding
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.sin

/** The whole land, a building, or one of its floors: `SITE` or their id. */
internal const val SITE = "site"

/** Where the walls of the floor seen are cut, when they come from a 3D file. */
private const val CUT = 1.347f
internal const val UNCUT = 1e6f
/** Between two floors, when a building is seen floor by floor. */
private const val SPREAD = 2.5f

/** A building or a floor in the view: where it is, and whether it shows. */
internal data class Spot(val x: Float, val z: Float, val rot: Float)

/** What shows and where, for a view (as `show()` in web/src/components/home3d/scene.ts). */
internal class HomeLayout(private val plan: HomePlan, private val places: ScenePlaces, val view: String) {
    private val levels = places.buildings.flatMap { b -> b.levels.map { it.id to (b to it) } }.toMap()
    val site = view == SITE
    val building = if (site) null else places.buildings.firstOrNull { it.id == view } ?: levels[view]?.first
    /** The floor seen alone; none: the land, or a building floor by floor. */
    val level = if (view == building?.id) null else levels[view]?.second
    val spread = building != null && level == null

    fun buildingOf(id: String) = places.buildings.firstOrNull { it.id == id }
    private fun planOf(b: SceneBuilding): PlanBuilding? = plan.buildings.firstOrNull { it.id == b.id }

    fun shows(b: SceneBuilding) = if (site) planOf(b) != null else b == building

    fun spotOf(b: SceneBuilding): Spot {
        val p = planOf(b)
        if (site && p != null) return Spot((p.x - plan.site.w / 2).toFloat(), (p.y - plan.site.d / 2).toFloat(), -p.rot.toFloat())
        val (x0, z0, x1, z1) = b.box
        return Spot(-(x0 + x1) / 2, -(z0 + z1) / 2, 0f)
    }

    val land get() = Spot(-(plan.site.w / 2).toFloat(), -(plan.site.d / 2).toFloat(), 0f)

    /** A floor shows from the ground up on the land, with those under it when it is seen alone. */
    fun shows(b: SceneBuilding, l: SceneLevel): Boolean {
        val seen = level ?: return shows(b) && (!site || l.rank >= 0)
        return shows(b) && l.rank <= seen.rank && (l.rank >= 0 || seen.rank < 0)
    }

    fun heightOf(l: SceneLevel) = l.z + if (spread) l.rank * SPREAD else 0f

    /** Its walls are cut to see inside. */
    fun cutOf(l: SceneLevel) = if (!site && (spread || l == level)) CUT else UNCUT

    /** A place of a floor (or of the land) in the view. */
    fun world(frame: String?, x: Float, y: Float, z: Float): Triple<Float, Float, Float>? {
        val found = levels[frame]
        val b = found?.first ?: places.buildings.firstOrNull { it.id == frame }
        val spot = if (b != null) spotOf(b) else land
        val up = found?.second?.let(::heightOf) ?: 0f
        val a = spot.rot * PI.toFloat() / 180
        return Triple(spot.x + x * cos(a) + z * sin(a), up + y, spot.z - x * sin(a) + z * cos(a))
    }

    /** The other way round: a point of the view in a floor. */
    fun within(b: SceneBuilding, x: Float, z: Float): Pair<Float, Float> {
        val spot = spotOf(b)
        val a = spot.rot * PI.toFloat() / 180
        val (dx, dz) = x - spot.x to z - spot.z
        return dx * cos(a) - dz * sin(a) to dx * sin(a) + dz * cos(a)
    }

    /** The land under the buildings shows under one of them; seen through, when it hides a basement. */
    fun lawnOf(b: SceneBuilding): Float = when {
        site || (level != null && level.rank < 0) -> 0f
        spread && b.low < 0 -> 0.28f
        else -> 1f
    }

    /** The land of an imported home shows in the place of the lawn, but over a basement. */
    fun groundOf(b: SceneBuilding) = site || if (level != null) level.rank >= 0 else b.low >= 0

    /** Where the north is, in degrees from the back of what is seen: a building seen alone does not stand as on the land. */
    val north get() = plan.site.north - (building?.let(::planOf)?.rot ?: 0.0)

    /** Where the rain and the snow fall. */
    val sky: SkyRoom
        get() {
            val (x0, z0, x1, z1) = building?.box ?: return SkyRoom(plan.site.w.toFloat(), plan.site.d.toFloat(), 11f)
            return SkyRoom(x1 - x0 + 7, z1 - z0 + 7, 6f, x1 - x0 + 0.5f, z1 - z0 + 0.5f)
        }

    fun roomsOf(l: SceneLevel) = plan.level(l.id)?.rooms.orEmpty()

    val framing: Framing
        get() {
            val b = building ?: return Framing(0f, 0.5f, 0f, hypot(plan.site.w, plan.site.d).toFloat() * 0.47f, 0.9f)
            fun wide(box: List<Float>) = hypot(box[2] - box[0], box[3] - box[1])
            if (level != null) {
                val own = level.box ?: b.box
                return Framing(
                    (own[0] + own[2] - b.box[0] - b.box[2]) / 2, level.z + 0.5f, (own[1] + own[3] - b.box[1] - b.box[3]) / 2,
                    wide(own) * 0.55f + 1, 0.82f,
                )
            }
            val lo = heightOf(b.levels.first())
            val hi = heightOf(b.levels.last()) + 1.6f
            return Framing(0f, (lo + hi) / 2, 0f, max(wide(b.box) * 0.85f, (hi - lo) / 2 + 2), 0.98f)
        }
}

/** [stands]: the outside wall it goes with is behind the rooms. */
internal fun PartCutaway.shows(cut: Boolean, stands: Boolean) = when (way) {
    "whole" -> !cut || stands
    "up" -> cut && stands
    "down" -> cut && !stands
    else -> false
}
