package com.breezone.app.data

import kotlinx.serialization.Serializable
import kotlinx.serialization.Transient

/** What a dashboard added to the menu is called, and the name of its icon. */
@Serializable
data class MenuBoard(val name: String = "", val icon: String = "")

/** An entry of the menu of an installation: a section, or a dashboard added to it ([mine]: by the user, who alone sees it). */
@Serializable
data class MenuItem(val id: String, val hidden: Boolean = false, val board: MenuBoard? = null, val mine: Boolean = false)

/** The sections hidden until the menu says otherwise, as on the web (`menu.ts`). */
private val OFF = setOf("home_3d")

/** Hidden until chosen on this phone: a menu arranged for the web lists it without meaning the bar of the app. */
private const val SCHEDULES = "schedules"

/**
 * The menu of an installation, arranged on the web by its administrators for everyone; [own]: what
 * was chosen on this phone, shown or not, by id; [order]: the pages as arranged on it, empty while
 * they follow the menu.
 */
@Serializable
data class InstallationMenu(
    val items: List<MenuItem> = emptyList(),
    @Transient val own: Map<String, Boolean> = emptyMap(),
    @Transient val order: List<String> = emptyList(),
) {
    /** The dashboard [id] when it is the user's own. */
    fun myBoard(id: String) = items.firstOrNull { it.id == id && it.mine }?.board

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
        val known = sections.toMap()
        return completed(items.map { it.id }, sections.map { it.first }).mapNotNull { id -> (items.firstOrNull { it.id == id }?.board?.let { board(id, it) } ?: known[id])?.let { id to it } }
    }

    /** The [pages], in the order of the menu, as this phone arranged them. */
    fun <T> arranged(pages: List<Pair<String, T>>): List<Pair<String, T>> {
        val known = pages.toMap()
        return completed(order, pages.map { it.first }).mapNotNull { id -> known[id]?.let { id to it } }
    }

    /**
     * Arranged as the menu does ([usual]), they follow it again. A page missing for now (its module
     * is off) keeps its place, after the one it followed.
     */
    fun arranging(ids: List<String>, usual: List<String>) = copy(order = if (ids == usual) emptyList() else completed(ids, order))

    /** [order] with those of [usual] it does not name, each after the one it usually follows. */
    private fun completed(order: List<String>, usual: List<String>): List<String> {
        if (order.isEmpty()) return usual
        val all = order.toMutableList()
        usual.forEachIndexed { i, id ->
            if (id !in all) {
                val before = usual.take(i).lastOrNull { it in all }
                all.add(if (before == null) 0 else all.indexOf(before) + 1, id)
            }
        }
        return all
    }
}
