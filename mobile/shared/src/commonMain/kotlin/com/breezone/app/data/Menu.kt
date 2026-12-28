package com.breezone.app.data

import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient

/** What a dashboard added to the menu is called, and the name of its icon. */
@Serializable
data class MenuBoard(val name: String = "", val icon: String = "")

/** An entry of the menu of an installation: a section, or a dashboard added to it. */
@Serializable
data class MenuItem(val id: String, val hidden: Boolean = false, val board: MenuBoard? = null)

/** The sections hidden until the menu says otherwise, as on the web (`menu.ts`). */
private val OFF = setOf("home_3d")

/** Hidden until chosen on this phone: a menu arranged for the web lists it without meaning the bar of the app. */
private const val SCHEDULES = "schedules"

/**
 * The menu of an installation, arranged on the web by its administrators for everyone; [own]: what
 * was chosen on this phone, shown or not, by id.
 */
@Serializable
data class InstallationMenu(val items: List<MenuItem> = emptyList(), @Transient val own: Map<String, Boolean> = emptyMap()) {
    fun hides(id: String?) = id != null && !(own[id] ?: usual(id))

    /** Shown when nothing was chosen on this phone. */
    private fun usual(id: String) = id != SCHEDULES && !(items.firstOrNull { it.id == id }?.hidden ?: (id in OFF))

    /** What is chosen as it usually is follows the menu again. */
    fun choosing(id: String, shown: Boolean) = copy(own = if (shown == usual(id)) own - id else own + (id to shown))

    /**
     * The sections the app has, by id and in its own order, as the menu orders them, with the
     * dashboards ([board]) and those hidden. One not listed goes after the one it usually follows.
     */
    fun <T : Any> ordered(sections: List<Pair<String, T>>, board: (String, MenuBoard) -> T): List<Pair<String, T>> {
        val order = items.map { it.id }.toMutableList()
        sections.forEachIndexed { i, (id, _) ->
            if (id !in order) {
                val before = sections.take(i).lastOrNull { it.first in order }
                order.add(if (before == null) 0 else order.indexOf(before.first) + 1, id)
            }
        }
        val known = sections.toMap()
        return order.mapNotNull { id -> (items.firstOrNull { it.id == id }?.board?.let { board(id, it) } ?: known[id])?.let { id to it } }
    }
}
