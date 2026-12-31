package com.breezone.app.data

import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.transformWhile
import kotlinx.coroutines.withContext
import kotlinx.io.buffered
import kotlinx.io.files.Path
import kotlinx.io.files.SystemFileSystem
import kotlinx.io.readString
import kotlinx.io.writeString
import kotlinx.serialization.KSerializer
import kotlinx.serialization.Serializable
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.builtins.serializer
import org.mobilenativefoundation.store.cache5.Cache
import org.mobilenativefoundation.store.cache5.CacheBuilder
import org.mobilenativefoundation.store.store5.Fetcher
import org.mobilenativefoundation.store.store5.SourceOfTruth
import org.mobilenativefoundation.store.store5.Store
import org.mobilenativefoundation.store.store5.StoreBuilder
import org.mobilenativefoundation.store.store5.StoreReadRequest
import org.mobilenativefoundation.store.store5.StoreReadResponse
import org.mobilenativefoundation.store.store5.StoreReadResponseOrigin
import kotlin.concurrent.Volatile
import kotlin.time.Duration.Companion.minutes

/** Something read from a server, known by its [path]; [lasting]: kept on the phone from one launch to the next. */
class Read<T : Any>(val path: String, val serializer: KSerializer<T>, val lasting: Boolean = false) {
    override fun equals(other: Any?) = other is Read<*> && other.path == path
    override fun hashCode() = path.hashCode()
}

/** What the screens show again at once when they come back. */
object Reads {
    fun dashboard(installationId: Long, page: String) =
        Read("/api/installations/$installationId/dashboard?page=$page", DashboardView.serializer(), lasting = true)
    val routines = Read("/api/routines", ListSerializer(Routine.serializer()), lasting = true)
    fun weather(installationId: Long) = Read("/api/weather?installation_id=$installationId", WeatherView.serializer(), lasting = true)
    fun outdoorHistory(hours: Int, installationId: Long) =
        Read("/api/weather/history?hours=$hours&installation_id=$installationId", ListSerializer(ListSerializer(Double.serializer())))

    val energyLive = Read("/api/energy/live", EnergyLive.serializer())
    fun energyDay(date: String? = null) = Read("/api/energy/day" + (date?.let { "?date=$it" } ?: ""), EnergyDay.serializer())
    fun energyDays(days: Int) = Read("/api/energy/days?days=$days", ListSerializer(DayEnergy.serializer()))
    val energyRange = Read("/api/energy/range", EnergyRange.serializer())
    val surplus = Read("/api/surplus", SurplusView.serializer())
    fun linky(days: Int, installationId: Long?) =
        Read("/api/energy/linky?days=$days" + (installationId?.let { "&installation_id=$it" } ?: ""), LinkyView.serializer())

    fun deviceHistory(deviceId: Long, hours: Int = 24, points: Int = 96) =
        Read("/api/devices/$deviceId/history?hours=$hours&points=$points", DeviceHistory.serializer())
    fun deviceHistoryOver(deviceId: Long, hours: Int) =
        Read("/api/devices/$deviceId/history?hours=$hours&bucket=${Periods.bucket(hours)}", DeviceHistory.serializer())
    fun deviceForecast(deviceId: Long) = Read("/api/devices/$deviceId/forecast", DeviceForecast.serializer())

    fun trends(installationId: Long, hours: Int = 24) =
        Read("/api/installations/$installationId/trends?hours=$hours", ListSerializer(ZoneTrend.serializer()))
    fun history(zone: Zone, hours: Int) = Read("${zonePath(zone)}/history?hours=$hours", ListSerializer(Reading.serializer()))
    fun historyRange(zone: Zone) = Read("${zonePath(zone)}/history/range", HistoryRange.serializer())
    fun daily(zone: Zone, days: Int) = Read("${zonePath(zone)}/daily?days=$days", ListSerializer(DayStats.serializer()))
}

internal fun zonePath(z: Zone) = "/api/installations/${z.installationId}/zones/${z.systemId}/${z.zoneId}"

/** A server as last seen, shown at the next launch until it answers. */
@Serializable
data class KeptServer(
    /** When it was confirmed by the server. */
    val at: Long,
    val user: User? = null,
    val installations: List<Installation> = emptyList(),
    val remote: List<CloudInstallation> = emptyList(),
    val nodes: List<LinkedNode> = emptyList(),
    val serverVersion: String? = null,
    val devices: List<DeviceView> = emptyList(),
    val rooms: List<Room> = emptyList(),
    val scenes: List<SceneView> = emptyList(),
    val pages: List<UiPage> = emptyList(),
    val linkyGrid: Boolean = false,
    val home: HomePlanView? = null,
    val devicesLoaded: Boolean = false,
    val menus: Map<Long, InstallationMenu> = emptyMap(),
)

private val KEPT_SERVER = Read("server", KeptServer.serializer(), lasting = true)

/**
 * The last answers of one server: shown at once, then read again (Store, of Mobile Native Foundation).
 * They stay in memory for some minutes; the lasting ones are also in [folder], a part of the cache
 * directory only this app reads (none: nothing is written).
 */
class Answers(scope: CoroutineScope, private val folder: Path?, fetch: suspend (Read<*>) -> Any) {
    private val memory: Cache<Read<*>, Any> = CacheBuilder<Read<*>, Any>().maximumSize(150).expireAfterWrite(10.minutes).build()

    private val writing = Mutex()

    @Volatile
    private var forgotten = false

    // The memory is behind the source of truth and not in Store, which could not be asked without suspending.
    private val store: Store<Read<*>, Any> = StoreBuilder
        .from(
            fetcher = Fetcher.of { read: Read<*> -> fetch(read) },
            sourceOfTruth = SourceOfTruth.of<Read<*>, Any, Any>(
                nonFlowReader = { read -> memory.getIfPresent(read) ?: load(read)?.also { memory.put(read, it) } },
                writer = ::write,
            ),
        )
        .disableCache()
        .scope(scope)
        .build()

    /** The last answer, when it is in memory. */
    @Suppress("UNCHECKED_CAST")
    fun <T : Any> last(read: Read<T>): T? = memory.getIfPresent(read) as T?

    /** The last answer if there is one, then the one of the server; nothing more when it does not answer. */
    @Suppress("UNCHECKED_CAST")
    fun <T : Any> read(read: Read<T>): Flow<T> = store.stream(StoreReadRequest.cached(read, refresh = true)).transformWhile { response ->
        response.dataOrNull()?.let { emit(it as T) }
        val answered = response is StoreReadResponse.Data || response is StoreReadResponse.Error || response is StoreReadResponse.NoNewData
        val last = answered && response.origin is StoreReadResponseOrigin.Fetcher
        last.not()
    }

    /** Keeps what the app itself just saved on the server. */
    suspend fun <T : Any> keep(read: Read<T>, value: T) = write(read, value)

    suspend fun keptServer(): KeptServer? =
        store.stream(StoreReadRequest.localOnly(KEPT_SERVER)).first { it is StoreReadResponse.Data || it is StoreReadResponse.NoNewData || it is StoreReadResponse.Error }
            .dataOrNull() as KeptServer?

    suspend fun keepServer(server: KeptServer) = write(KEPT_SERVER, server)

    /** The user signed out: nothing of the server stays, not even an answer on its way. */
    fun forget() {
        forgotten = true
        memory.invalidateAll()
        val _ = runCatching {
            val dir = folder?.takeIf { SystemFileSystem.exists(it) } ?: return
            SystemFileSystem.list(dir).forEach { SystemFileSystem.delete(it) }
            SystemFileSystem.delete(dir)
        }
    }

    private fun file(read: Read<*>) = folder?.takeIf { read.lasting }?.let { Path(it, fingerprint(read.path.encodeToByteArray()) + ".json") }

    @Suppress("UNCHECKED_CAST")
    private suspend fun write(read: Read<*>, value: Any) {
        if (forgotten) return
        memory.put(read, value)
        val file = file(read)
        if (file != null) withContext(Dispatchers.Default) {
            val text = FzJson.encodeToString(read.serializer as KSerializer<Any>, value)
            writing.withLock { runCatching {
                SystemFileSystem.createDirectories(folder!!)
                // Under its name once whole.
                val part = Path(folder, "${file.name}.part")
                SystemFileSystem.sink(part).buffered().use { it.writeString(text) }
                SystemFileSystem.atomicMove(part, file)
            }.onFailure { logError("answer not kept", it) } }
        }
        if (forgotten) forget()
    }

    /** Null as well for a file of another version of the app, that cannot be read any more. */
    private suspend fun load(read: Read<*>): Any? {
        val file = file(read) ?: return null
        return withContext(Dispatchers.Default) {
            runCatching {
                if (!SystemFileSystem.exists(file)) null
                else FzJson.decodeFromString(read.serializer, SystemFileSystem.source(file).buffered().use { it.readString() })
            }.getOrNull()
        }
    }
}
