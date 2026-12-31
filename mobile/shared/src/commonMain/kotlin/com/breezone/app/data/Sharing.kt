package com.breezone.app.data

/**
 * This list with the instances of [before] for the elements that did not change, and [before]
 * itself when nothing did. Each reading of a server makes new objects: Compose compares by instance
 * the classes that hold a list, and would draw again every card at each of them.
 */
internal fun <T : Any, K> List<T>.sharing(before: List<T>, key: (T) -> K, merge: (new: T, old: T) -> T = { new, _ -> new }): List<T> {
    if (this === before || before.isEmpty()) return this
    val known = before.associateBy(key)
    val shared = map { new ->
        val old = known[key(new)]
        when {
            old == null || old === new -> new
            old == new -> old
            else -> merge(new, old)
        }
    }
    return if (shared.size == before.size && shared.indices.all { shared[it] === before[it] }) before else shared
}

private fun <T> T.orSame(before: T): T = if (this == before) before else this

internal fun ServerState.sharing(before: ServerState): ServerState {
    if (this === before) return this
    return copy(
        installations = installations.sharing(before.installations, { it.id }) { new, old ->
            new.copy(zones = new.zones.sharing(old.zones, { it.systemId to it.zoneId }))
        },
        remote = remote.orSame(before.remote),
        nodes = nodes.orSame(before.nodes),
    )
}

internal fun ServerDevices.sharing(before: ServerDevices): ServerDevices {
    if (this === before) return this
    return copy(
        devices = devices.sharing(before.devices, { it.id }),
        rooms = rooms.orSame(before.rooms),
        scenes = scenes.orSame(before.scenes),
        pages = pages.orSame(before.pages),
        home = home.orSame(before.home),
    )
}
