package com.breezone.app.data

import kotlinx.serialization.Serializable

/** What a dashboard added to the menu is called, and the name of its icon. */
@Serializable
data class MenuBoard(val name: String = "", val icon: String = "")

/** An entry of the menu of an installation: a section, or a dashboard added to it. */
@Serializable
data class MenuItem(val id: String, val hidden: Boolean = false, val board: MenuBoard? = null)

/** The menu of an installation, the same for everyone, arranged on the web by its administrators. */
@Serializable
data class InstallationMenu(val items: List<MenuItem> = emptyList()) {
    fun hides(id: String?) = id != null && items.any { it.id == id && it.hidden }

    /**
     * The sections the app has, by id and in its own order, as the menu arranges them: without those
     * hidden, with the dashboards ([board]). One not listed goes after the one it usually follows.
     */
    fun <T : Any> arrange(sections: List<Pair<String, T>>, board: (String, MenuBoard) -> T): List<T> {
        val order = items.map { it.id }.toMutableList()
        sections.forEachIndexed { i, (id, _) ->
            if (id !in order) {
                val before = sections.take(i).lastOrNull { it.first in order }
                order.add(if (before == null) 0 else order.indexOf(before.first) + 1, id)
            }
        }
        val shown = sections.toMap()
        return order.filterNot(::hides).mapNotNull { id -> items.firstOrNull { it.id == id }?.board?.let { board(id, it) } ?: shown[id] }
    }
}
