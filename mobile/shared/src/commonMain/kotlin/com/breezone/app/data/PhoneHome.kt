package com.breezone.app.data

import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer

/** A server this phone tells whether its owner is home. */
@Serializable
data class HomeLink(
    val server: String,
    /** The system wakes the app when it enters or leaves the home (iOS). */
    val zone: Boolean = false,
    /** The point of the home on the map; it never leaves for anywhere else than the system. */
    val latitude: Double? = null,
    val longitude: Double? = null,
    /** What the system last said of the zone. */
    val inside: Boolean? = null,
) {
    val watched get() = zone && latitude != null && longitude != null
}

/** What the presence needs from Android or iOS. */
interface HomePlatform {
    /** The system can wake the app around a place (iOS). */
    val zones: Boolean

    /** The address of this phone on the Wi-Fi; null when it is not on one. */
    suspend fun wifiAddress(): String?

    /** What is answered at [url] through the Wi-Fi, or null. */
    suspend fun readOnWifi(url: String): String?

    fun zoneAllowed(): Boolean

    /** Asks for the position "Always", needed for the zone. */
    suspend fun askZone(): Boolean

    fun openSettings()

    /** Has the system wake the app for these servers, and for these only. */
    fun watch(links: List<HomeLink>)

    fun read(): String?

    fun write(links: String?)
}

private val homeLinks = ListSerializer(HomeLink.serializer())

fun HomePlatform.links(): List<HomeLink> = read()?.let { runCatching { FzJson.decodeFromString(homeLinks, it) }.getOrNull() }.orEmpty()

/** A server at an address of a home network: it cannot be told anything from outside. */
fun onHomeNetwork(url: String): Boolean {
    val host = url.substringAfter("://").substringBefore('/').substringBefore(':').lowercase()
    if (host.endsWith(".local")) return true
    val ip = host.split('.').map { it.toIntOrNull() ?: return false }
    if (ip.size != 4) return false
    return ip[0] == 10 || (ip[0] == 192 && ip[1] == 168) || (ip[0] == 172 && ip[1] in 16..31)
}

/**
 * Tells the servers whether this phone is home: it reaches them at their local address, through
 * the Wi-Fi, and it is really them that answer. Checked when the app opens and when the system
 * says that the network, or the zone around the home, changed.
 */
class PhoneHome(
    private val servers: StateFlow<List<ServerState>>,
    private val api: (String) -> BreezoneApi?,
    private val platform: HomePlatform,
    private val scope: CoroutineScope,
) {
    private val mutex = Mutex()
    private val _links = MutableStateFlow(platform.links())
    val links: StateFlow<List<HomeLink>> = _links.asStateFlow()

    private val _views = MutableStateFlow<Map<String, PhonePresenceView>>(emptyMap())

    /** What each server last answered; those too old for it are absent. */
    val views: StateFlow<Map<String, PhonePresenceView>> = _views.asStateFlow()

    val zones: Boolean get() = platform.zones

    init {
        scope.launch {
            servers.map { list -> list.filterNot { it.signedOut }.map { it.account.id }.toSet() }.distinctUntilChanged().collect { known ->
                mutex.withLock { save(_links.value.filter { it.server in known }) }
            }
        }
        scope.launch {
            var before = emptySet<String>()
            servers.map { list -> list.filter { it.live == Live.Live }.map { it.account.id }.toSet() }.distinctUntilChanged().collect { live ->
                (live - before).forEach { tryCheck(it) }
                before = live
            }
        }
    }

    fun zoneAllowed() = platform.zoneAllowed()

    fun openSettings() = platform.openSettings()

    /** The app is opened again. */
    fun checkSoon() {
        scope.launch { servers.value.filter { it.live == Live.Live }.forEach { tryCheck(it.account.id) } }
    }

    /** Woken by the system: a network that has just changed may not answer at once. */
    suspend fun checkAll() = _links.value.forEach { link ->
        for (wait in listOf(0L, 3_000L, 8_000L)) {
            delay(wait)
            if (tryCheck(link.server)) break
        }
    }

    /** The system says that this phone entered or left the zone around the home of a server. */
    suspend fun zoneChanged(server: String, inside: Boolean) {
        mutex.withLock { change(server) { it.copy(inside = inside) } }
        checkAll()
    }

    suspend fun turnOn(server: String) = mutex.withLock {
        val api = checkNotNull(api(server))
        report(server, api, api.turnOnPhonePresence())
    }

    suspend fun turnOff(server: String) = mutex.withLock {
        checkNotNull(api(server)).turnOffPhonePresence()
        save(_links.value.filterNot { it.server == server })
        _views.update { it + (server to PhonePresenceView()) }
    }

    /** False when the position "Always" is refused. */
    suspend fun setZone(server: String, on: Boolean): Boolean {
        if (on && !platform.askZone()) return false
        mutex.withLock { change(server) { it.copy(zone = on, inside = null) } }
        tryCheck(server)
        return true
    }

    /** False when the server does not answer. */
    private suspend fun tryCheck(server: String): Boolean = try {
        mutex.withLock { api(server)?.let { report(server, it, it.phonePresence()) } }
        true
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        // Too old a server says 404: asking it again is no use.
        (e as? ApiException)?.status == 404
    }

    private suspend fun report(server: String, api: BreezoneApi, view: PhonePresenceView) {
        val link = keep(server, view)
        if (link == null || view.instance == null) {
            _views.update { it + (server to view) }
            return
        }
        val address = platform.wifiAddress()
        val home = when {
            address != null && reached(view, api.base) -> true
            link.watched && platform.zoneAllowed() -> link.inside
            view.lanUrl == null && !onHomeNetwork(api.base) -> null
            else -> false
        }
        // A server that hears nothing from outside must keep counting on the silence of the phone.
        val zone = link.watched && platform.zoneAllowed() && !onHomeNetwork(api.base)
        val now = api.reportPhonePresence(PhoneReport(home, address.takeIf { home == true }, zone))
        _views.update { it + (server to now) }
    }

    private suspend fun reached(view: PhonePresenceView, base: String): Boolean {
        // It has just answered at its local address.
        if (onHomeNetwork(base)) return true
        val lan = view.lanUrl ?: return false
        repeat(2) { if (platform.readOnWifi("$lan/media/instance")?.trim() == view.instance) return true }
        return false
    }

    /** Follows what the server knows of this phone; null when it does not tell who is home. */
    private fun keep(server: String, view: PhonePresenceView): HomeLink? {
        val known = _links.value.firstOrNull { it.server == server }
        if (view.phone == null) {
            if (known != null) save(_links.value - known)
            return null
        }
        val link = (known ?: HomeLink(server)).let {
            val moved = it.latitude != view.place?.latitude || it.longitude != view.place?.longitude
            it.copy(latitude = view.place?.latitude, longitude = view.place?.longitude, inside = if (moved) null else it.inside)
        }
        save(_links.value.filterNot { it.server == server } + link)
        return link
    }

    private fun change(server: String, block: (HomeLink) -> HomeLink) = save(_links.value.map { if (it.server == server) block(it) else it })

    private fun save(links: List<HomeLink>) {
        val before = _links.value
        if (links.toSet() == before.toSet()) return
        _links.value = links
        platform.write(if (links.isEmpty()) null else FzJson.encodeToString(homeLinks, links))
        // What the system says of a zone does not change what it watches.
        if (links.map { it.copy(inside = null) }.toSet() != before.map { it.copy(inside = null) }.toSet()) platform.watch(links)
    }
}
