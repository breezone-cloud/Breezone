package com.breezone.app.data

import com.breezone.app.resources.Res
import com.breezone.app.resources.push_not_kept
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import org.jetbrains.compose.resources.getString
import kotlin.io.encoding.Base64

/** `GET /api/push`: whether a server sends notifications to phones, and what it knows of this one. */
@Serializable
data class PushView(
    val available: Boolean = false,
    /** This account gets the messages of the home, those about devices it sees. */
    val receives: Boolean = false,
    val phone: PushPhone? = null,
)

@Serializable
data class PushPhone(
    @SerialName("ref") val reference: String,
    /** False when an administrator switched them off on this phone; its owner may turn them on again. */
    val enabled: Boolean = true,
    val lastSentAt: Long? = null,
    val lastError: String? = null,
)

/** What a notification says, once decrypted. */
@Serializable
data class PushMessage(val title: String, val body: String, val at: Long = 0)

/**
 * A server that sends its notifications to this phone. The iOS notification extension reads these
 * too (iosApp/NotificationService/PushMessage.swift): keep the names of the fields in step.
 */
@Serializable
data class PushLink(
    val server: String,
    /** What the notifications carry to tell which server they come from. */
    @SerialName("ref") val reference: String,
    /** Base64 of the AES-256 key of this server's notifications. */
    val key: String,
    /** The Firebase token the server was given. */
    val token: String,
    /** The server's name, only when the phone has several. */
    val label: String? = null,
) {
    fun title(message: PushMessage) = if (label == null) message.title else "${message.title} · $label"
}

/** What the notifications need from Android or iOS. */
interface PushPlatform {
    /** "android" or "ios", as the server expects it. */
    val name: String

    /** False in the builds without a Firebase configuration. */
    val available: Boolean

    /** The system lets this app show notifications. */
    suspend fun allowed(): Boolean

    fun openSettings()

    suspend fun token(): String

    /** Gives the token up: nothing sent to it arrives any more. */
    suspend fun release()

    fun randomKey(): ByteArray

    fun read(): String?

    fun write(links: String?)
}

/** The servers this phone gets notifications from; usable without starting the [Hub]. */
class PushLinks(private val platform: PushPlatform) {
    private val serializer = ListSerializer(PushLink.serializer())
    private val _all = MutableStateFlow(load())
    val all: StateFlow<List<PushLink>> = _all.asStateFlow()

    private fun load() = platform.read()?.let { runCatching { FzJson.decodeFromString(serializer, it) }.getOrNull() }.orEmpty()

    operator fun get(server: String) = _all.value.firstOrNull { it.server == server }

    fun byReference(reference: String) = _all.value.firstOrNull { it.reference == reference }

    /** False when the secure storage did not keep them. */
    fun set(links: List<PushLink>): Boolean {
        if (links == _all.value) return true
        platform.write(if (links.isEmpty()) null else FzJson.encodeToString(serializer, links))
        _all.value = load()
        return _all.value == links
    }
}

/** A notification the user tapped, by the server it comes from; the app opens on its house. */
object PushOpened {
    private val _server = MutableStateFlow<String?>(null)
    val server: StateFlow<String?> = _server.asStateFlow()

    fun open(server: String) {
        _server.value = server
    }

    fun consume() {
        _server.value = null
    }
}

/** Turns the notifications of each server on or off on this phone, and keeps the servers up to date. */
class Push(
    private val servers: StateFlow<List<ServerState>>,
    private val api: (String) -> BreezoneApi?,
    private val links: PushLinks,
    private val platform: PushPlatform,
    private val scope: CoroutineScope,
) {
    private val mutex = Mutex()

    val available: Boolean get() = platform.available
    val all: StateFlow<List<PushLink>> get() = links.all

    init {
        if (platform.available) {
            scope.launch { servers.collect { follow(it) } }
            scope.launch {
                var before = emptySet<String>()
                servers.map { list -> list.filter { it.live == Live.Live }.map { it.account.id }.toSet() }.distinctUntilChanged().collect { live ->
                    (live - before).forEach { id -> quietly("notifications of a server") { renew(id) } }
                    before = live
                }
            }
        }
    }

    suspend fun allowed() = platform.allowed()

    fun openSettings() = platform.openSettings()

    /** Registers this phone on a server; the system must already allow the notifications. */
    suspend fun turnOn(server: String): PushView = mutex.withLock { register(server, platform.token(), enabled = true) }

    suspend fun turnOff(server: String) = mutex.withLock {
        api(server)?.deletePush()
        links.set(links.all.value.filterNot { it.server == server })
        if (links.all.value.isEmpty()) quietly("the notification token") { platform.release() }
    }

    /** Firebase changed the token of this phone. */
    suspend fun renewAll() = links.all.value.forEach { link -> quietly("notifications of a server") { renew(link.server) } }

    private suspend fun renew(server: String) = mutex.withLock {
        val link = links[server] ?: return@withLock
        val view = api(server)?.push() ?: return@withLock
        if (!view.available || !view.receives) return@withLock
        val token = platform.token()
        if (view.phone?.reference != link.reference || link.token != token) register(server, token)
    }

    private suspend fun register(server: String, token: String, enabled: Boolean? = null): PushView {
        val api = checkNotNull(api(server))
        val key = links[server]?.key ?: Base64.encode(platform.randomKey())
        val view = api.registerPush(platform.name, token, key, enabled)
        val link = PushLink(server, checkNotNull(view.phone).reference, key, token, labelOf(server, servers.value))
        if (!links.set(links.all.value.filterNot { it.server == server } + link)) {
            api.deletePush()
            error(getString(Res.string.push_not_kept))
        }
        return view
    }

    /** Servers removed, left or renamed. */
    private suspend fun follow(list: List<ServerState>) = mutex.withLock {
        val kept = links.all.value.filter { link -> list.any { it.account.id == link.server && !it.signedOut } }
        val dropped = kept.size < links.all.value.size
        links.set(kept.map { it.copy(label = labelOf(it.server, list)) })
        if (dropped) {
            // The server may not have heard that this phone left: a new token makes sure of it.
            quietly("the notification token") { platform.release() }
            scope.launch { renewAll() }
        }
    }

    private fun labelOf(server: String, list: List<ServerState>): String? {
        val real = list.filterNot { isDemo(it.account.url) }
        return if (real.size > 1) real.firstOrNull { it.account.id == server }?.account?.label else null
    }

    private suspend fun quietly(what: String, block: suspend () -> Unit) = try {
        block()
    } catch (e: CancellationException) {
        throw e
    } catch (e: Exception) {
        logError(what, e)
    }
}
