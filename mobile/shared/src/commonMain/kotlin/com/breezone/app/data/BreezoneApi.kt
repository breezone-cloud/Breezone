package com.breezone.app.data

import kotlinx.coroutines.withContext
import kotlinx.coroutines.Dispatchers
import io.ktor.client.HttpClient
import io.ktor.client.plugins.websocket.webSocket
import io.ktor.client.request.header
import io.ktor.client.request.request
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.client.statement.bodyAsBytes
import io.ktor.client.statement.bodyAsText
import io.ktor.http.ContentType
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.contentType
import io.ktor.http.encodeURLParameter
import io.ktor.http.encodeURLPathPart
import io.ktor.http.isSuccess
import io.ktor.websocket.Frame
import io.ktor.websocket.readText
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.put
import com.breezone.app.resources.Res
import com.breezone.app.resources.error_app_too_old
import com.breezone.app.resources.error_app_version_needed
import com.breezone.app.resources.error_server_too_old
import com.breezone.app.resources.error_invalid_credentials
import com.breezone.app.resources.error_not_breezone
import com.breezone.app.resources.error_session_expired
import org.jetbrains.compose.resources.getString
import kotlin.time.Clock

/** The server refused our credentials: the user must sign in again. */
class AuthRequiredException(message: String = "session expired") : Exception(message)

class ApiException(val status: Int, message: String) : Exception(message)

fun normalizeUrl(url: String): String {
    var u = url.trim().trimEnd('/')
    if (!u.startsWith("http://") && !u.startsWith("https://")) u = "https://$u"
    return u
}

private fun errorMessage(body: String, status: HttpStatusCode): String =
    runCatching { FzJson.parseToJsonElement(body).jsonObject["error"]?.toString()?.trim('"') }.getOrNull()
        ?: status.description

suspend fun incompatible(update: UpdateNeeded, serverVersion: String?, minAppVersion: String? = null) = IncompatibleException(
    update,
    serverVersion,
    when {
        update == UpdateNeeded.Server -> getString(Res.string.error_server_too_old, serverVersion ?: "?")
        minAppVersion != null -> getString(Res.string.error_app_version_needed, serverVersion ?: "?", minAppVersion)
        else -> getString(Res.string.error_app_too_old)
    },
    minAppVersion,
)

/** Throws [IncompatibleException] when the app and the server cannot work together. */
suspend fun checkCompatible(health: Health) {
    val update = updateNeeded(health) ?: return
    // The version is named only when it is the reason, not the API level.
    val asked = health.minAppVersion.takeIf { update == UpdateNeeded.App && health.minClientApi <= CLIENT_API }
    throw incompatible(update, health.version, asked)
}

class BreezoneDiscovery(private val http: HttpClient) {
    /** Checks that `url` is a Breezone server; returns whether it still needs its first setup. */
    suspend fun probe(url: String): SetupStatus {
        val base = normalizeUrl(url)
        val response = http.request("$base/health") { header(CLIENT_API_HEADER, CLIENT_API) }
        val health = runCatching { FzJson.decodeFromString(Health.serializer(), response.bodyAsText()) }.getOrNull()
        if (!response.status.isSuccess() || health?.status != "ok") {
            throw ApiException(response.status.value, getString(Res.string.error_not_breezone))
        }
        checkCompatible(health)
        return FzJson.decodeFromString(http.request("$base/api/setup") { header(CLIENT_API_HEADER, CLIENT_API) }.bodyAsText())
    }

    suspend fun login(url: String, username: String, password: String, setup: Boolean = false): TokenPair {
        val base = normalizeUrl(url)
        val path = if (setup) "/api/setup" else "/api/auth/login"
        val response = http.request("$base$path") {
            method = HttpMethod.Post
            header(CLIENT_API_HEADER, CLIENT_API)
            contentType(ContentType.Application.Json)
            setBody(
                buildJsonObject {
                    put("username", username.trim())
                    put("password", password)
                    put("device_name", deviceName())
                    deviceId(base)?.let { put("device_id", it) }
                }.toString(),
            )
        }
        val body = response.bodyAsText()
        if (response.status == HttpStatusCode.UpgradeRequired) throw incompatible(UpdateNeeded.App, null)
        if (!response.status.isSuccess()) {
            val msg = errorMessage(body, response.status)
            throw ApiException(
                response.status.value,
                when (msg) {
                    "invalid username or password" -> getString(Res.string.error_invalid_credentials)
                    else -> msg
                },
            )
        }
        return FzJson.decodeFromString(body)
    }
}

/**
 * Client of one Breezone server. Keeps a short-lived access token in memory and refreshes it
 * with the long-lived refresh token, which is rotated by the server and persisted immediately
 * in the secure store (`onRefreshTokenRotated`).
 */
class BreezoneApi(
    private val http: HttpClient,
    val account: ServerAccount,
    private val onRefreshTokenRotated: (String) -> Unit,
) {
    val base = normalizeUrl(account.url)
    private val mutex = Mutex()
    private var accessToken: String? = null
    private var accessExpiresAt = 0L
    private var refreshToken: String? = account.refreshToken

    var user: User? = null
        private set

    fun seed(pair: TokenPair) {
        accessToken = pair.accessToken
        accessExpiresAt = now() + pair.expiresIn - 30
        refreshToken = pair.refreshToken
        user = pair.user
    }

    private fun now() = Clock.System.now().epochSeconds

    private suspend fun token(forceRefresh: Boolean = false): String = mutex.withLock {
        val current = accessToken
        if (!forceRefresh && current != null && now() < accessExpiresAt) return current
        val refresh = refreshToken ?: throw AuthRequiredException(getString(Res.string.error_session_expired))
        val response = http.request("$base/api/auth/refresh") {
            header(CLIENT_API_HEADER, CLIENT_API)
            method = HttpMethod.Post
            contentType(ContentType.Application.Json)
            setBody(
                buildJsonObject {
                    put("refresh_token", refresh)
                    deviceId(base)?.let { put("device_id", it) }
                }.toString(),
            )
        }
        val body = response.bodyAsText()
        if (response.status == HttpStatusCode.Unauthorized) {
            refreshToken = null
            throw AuthRequiredException(getString(Res.string.error_session_expired))
        }
        if (!response.status.isSuccess()) throw ApiException(response.status.value, errorMessage(body, response.status))
        val pair = FzJson.decodeFromString<TokenPair>(body)
        seed(pair)
        onRefreshTokenRotated(pair.refreshToken)
        pair.accessToken
    }

    // Every try of an action carries the same key: the server runs it once.
    private suspend fun send(method: HttpMethod, path: String, body: String?, retry: Boolean = true, key: String? = actionKey(method)): HttpResponse {
        val bearer = "Bearer ${token()}"
        val once: suspend () -> HttpResponse = {
            http.request("$base$path") {
                this.method = method
                header("Authorization", bearer)
                header(CLIENT_API_HEADER, CLIENT_API)
                if (key != null) header(IDEMPOTENCY_HEADER, key)
                if (body != null) {
                    contentType(ContentType.Application.Json)
                    setBody(body)
                }
            }
        }
        val response = if (key != null) withRetry(once) else once()
        if (response.status == HttpStatusCode.Unauthorized && retry) {
            token(forceRefresh = true)
            return send(method, path, body, retry = false, key = key)
        }
        if (response.status == HttpStatusCode.Unauthorized) throw AuthRequiredException(getString(Res.string.error_session_expired))
        if (response.status == HttpStatusCode.UpgradeRequired) throw incompatible(UpdateNeeded.App, null)
        return response
    }

    private suspend inline fun <reified T> call(method: HttpMethod, path: String, body: String? = null): T {
        val response = send(method, path, body)
        if (!response.status.isSuccess()) throw ApiException(response.status.value, errorMessage(response.bodyAsText(), response.status))
        // The screens call from the main thread: a long answer decoded there makes the scroll stutter.
        return withContext(Dispatchers.Default) { FzJson.decodeFromString<T>(response.bodyAsText()) }
    }

    private suspend fun callUnit(method: HttpMethod, path: String, body: String? = null) {
        val response = send(method, path, body)
        if (!response.status.isSuccess()) throw ApiException(response.status.value, errorMessage(response.bodyAsText(), response.status))
    }

    suspend fun <T : Any> read(read: Read<T>): T {
        val response = send(HttpMethod.Get, read.path, null)
        if (!response.status.isSuccess()) throw ApiException(response.status.value, errorMessage(response.bodyAsText(), response.status))
        return withContext(Dispatchers.Default) { FzJson.decodeFromString(read.serializer, response.bodyAsText()) }
    }

    /** Versions of the server, checked at every (re)connection. */
    suspend fun health(): Health =
        FzJson.decodeFromString(Health.serializer(), http.request("$base/health") { header(CLIENT_API_HEADER, CLIENT_API) }.bodyAsText())

    suspend fun me(): User = call<User>(HttpMethod.Get, "/api/me").also { user = it }
    /** What is new since the account last looked; [all]: every version up to the one running. */
    suspend fun news(all: Boolean = false): News = call(HttpMethod.Get, if (all) "/api/news?all=true" else "/api/news")
    suspend fun newsSeen() = callUnit(HttpMethod.Put, "/api/me/news-seen", "{}")
    suspend fun nodes(): List<LinkedNode> = call(HttpMethod.Get, "/api/nodes")
    suspend fun nodeCertificate(id: Long): NodeCertificate = call(HttpMethod.Get, "/api/nodes/$id/certificate")
    suspend fun trustNodeCertificate(id: Long, fingerprint: String): LinkedNode =
        call(HttpMethod.Put, "/api/nodes/$id/certificate", buildJsonObject { put("fingerprint", fingerprint) }.toString())
    suspend fun status(): List<Installation> = call(HttpMethod.Get, "/api/status")
    suspend fun devices(): List<DeviceView> = call(HttpMethod.Get, "/api/devices")
    suspend fun rooms(): List<Room> = call(HttpMethod.Get, "/api/rooms")
    /** The catalog of traits the server knows (their fields, actions and presentation). */
    suspend fun traits(): List<CatalogTrait> = call(HttpMethod.Get, "/api/traits")

    /** The pages of the modules (none before Breezone 0.14). */
    suspend fun uiPages(): List<UiPage> = call(HttpMethod.Get, "/api/ui/pages")
    /** The modules of the server (administrators). */
    suspend fun modules(): List<ModuleInfo> = call(HttpMethod.Get, "/api/modules")
    /** Administrators only; 404 when no border router is chosen for Matter. */
    suspend fun threadCredentials(): ThreadCredentials = call(HttpMethod.Get, "/api/thread/credentials")
    /** The weather of an installation (servers before 0.11.0-beta.19 give that of the home). */
    suspend fun weather(installationId: Long): WeatherView = read(Reads.weather(installationId))
    suspend fun energyLive(): EnergyLive = read(Reads.energyLive)

    /** The devices automations put on the solar surplus, in the order it is shared. */
    suspend fun surplus(): SurplusView = read(Reads.surplus)

    /** Load shedding and the open windows (none before Breezone 0.17.1). */
    suspend fun shedding(): SheddingView = call(HttpMethod.Get, "/api/shedding")

    suspend fun setRoomWindow(roomId: Long, enabled: Boolean, delayMinutes: Int): SheddingView =
        call(HttpMethod.Put, "/api/rooms/$roomId/window", buildJsonObject { put("enabled", enabled); put("delay_minutes", delayMinutes) }.toString())

    /** The picture of a camera now (its last event's for a doorbell). */
    suspend fun picture(deviceId: Long): ByteArray {
        val response = send(HttpMethod.Get, "/api/devices/$deviceId/picture", null)
        if (!response.status.isSuccess()) throw ApiException(response.status.value, errorMessage(response.bodyAsText(), response.status))
        return response.bodyAsBytes()
    }

    /** The plan of the home, for its 3D view. */
    suspend fun homePlan(): HomePlanView = call(HttpMethod.Get, "/api/home/plan")

    suspend fun homeModel(id: String): ByteArray {
        val response = send(HttpMethod.Get, "/api/home/models/${id.encodeURLPathPart()}", null)
        if (!response.status.isSuccess()) throw ApiException(response.status.value, errorMessage(response.bodyAsText(), response.status))
        return response.bodyAsBytes()
    }

    /** Opens (or joins) the live view of a camera, once its first seconds are there. */
    suspend fun openLive(deviceId: Long): LiveOpened = call(HttpMethod.Post, "/api/devices/$deviceId/live")

    /** Costed at the tariff of [installationId]; a home another server shares is asked of that server. */
    suspend fun linky(days: Int = 30, installationId: Long? = null): LinkyView = read(Reads.linky(days, installationId))
    /** The energy of a local day ("YYYY-MM-DD"), today by default. */
    suspend fun energyDay(date: String? = null): EnergyDay = read(Reads.energyDay(date))
    /** The energy day by day, over the last [days]. */
    suspend fun energyDays(days: Int): List<DayEnergy> = read(Reads.energyDays(days))
    /** The first day the home has an energy measure of. */
    suspend fun energyRange(): EnergyRange = read(Reads.energyRange)
    /** The price of electricity of an installation now, and the Tempo colours. */
    suspend fun price(installationId: Long): PriceView = call(HttpMethod.Get, "/api/installations/$installationId/electricity/price?hours=24")
    /** The same with the periods of the whole local day (servers before 0.12.1 give the next 24 hours). */
    suspend fun priceToday(installationId: Long): PriceView = call(HttpMethod.Get, "/api/installations/$installationId/electricity/price?today=true")
    suspend fun deviceHistoryOver(deviceId: Long, hours: Int): DeviceHistory = read(Reads.deviceHistoryOver(deviceId, hours))
    suspend fun chargeProfiles(): List<ChargeProfileView> = call(HttpMethod.Get, "/api/charging/profiles")
    suspend fun createChargeProfile(p: ChargeProfileWrite): ChargeProfileView =
        call(HttpMethod.Post, "/api/charging/profiles", FzJson.encodeToString(ChargeProfileWrite.serializer(), p))
    suspend fun saveChargeProfile(id: Long, p: ChargeProfileWrite): ChargeProfileView =
        call(HttpMethod.Put, "/api/charging/profiles/$id", FzJson.encodeToString(ChargeProfileWrite.serializer(), p))
    suspend fun deleteChargeProfile(id: Long) = callUnit(HttpMethod.Delete, "/api/charging/profiles/$id")
    suspend fun charging(deviceId: Long): ChargingView = call(HttpMethod.Get, "/api/devices/$deviceId/charging")
    suspend fun chargeAutomations(): List<ChargeRulePlan> = call(HttpMethod.Get, "/api/charging/automations")
    suspend fun chargeNow(deviceId: Long, input: ChargeNowInput): ChargingView =
        call(HttpMethod.Post, "/api/devices/$deviceId/charging/now", FzJson.encodeToString(ChargeNowInput.serializer(), input))
    suspend fun cancelChargeNow(deviceId: Long): ChargingView = call(HttpMethod.Delete, "/api/devices/$deviceId/charging/now")
    suspend fun setTakesCurrent(deviceId: Long, on: Boolean): ChargingView =
        call(HttpMethod.Put, "/api/devices/$deviceId/charging/current", buildJsonObject { put("on", on) }.toString())
    suspend fun comfortProfiles(): List<ComfortProfile> = call(HttpMethod.Get, "/api/comfort/profiles")
    suspend fun createComfortProfile(p: ComfortProfileWrite): ComfortProfile =
        call(HttpMethod.Post, "/api/comfort/profiles", FzJson.encodeToString(ComfortProfileWrite.serializer(), p))
    suspend fun saveComfortProfile(id: Long, p: ComfortProfileWrite): ComfortProfile =
        call(HttpMethod.Put, "/api/comfort/profiles/$id", FzJson.encodeToString(ComfortProfileWrite.serializer(), p))
    suspend fun deleteComfortProfile(id: Long) = callUnit(HttpMethod.Delete, "/api/comfort/profiles/$id")
    suspend fun comfortPlan(): ComfortPlan = call(HttpMethod.Get, "/api/comfort/plan")
    suspend fun deviceComfort(deviceId: Long): DeviceComfort = call(HttpMethod.Get, "/api/devices/$deviceId/comfort")
    suspend fun applyComfort(command: ComfortCommand): RunResult =
        call(HttpMethod.Post, "/api/comfort/apply", FzJson.encodeToString(ComfortCommand.serializer(), command))
    suspend fun deviceForecast(deviceId: Long): DeviceForecast = read(Reads.deviceForecast(deviceId))
    suspend fun deviceHistory(deviceId: Long, hours: Int = 24, points: Int = 96): DeviceHistory = read(Reads.deviceHistory(deviceId, hours, points))
    /** The outdoor temperature over the last hours: `[ts, °C]` points. */
    suspend fun outdoorHistory(hours: Int, installationId: Long): List<List<Double>> = read(Reads.outdoorHistory(hours, installationId))
    suspend fun scenes(): List<SceneView> = call(HttpMethod.Get, "/api/scenes")
    /** The devices that keep a history, and its fields: what a chart can show. */
    suspend fun charted(): List<Charted> = call(HttpMethod.Get, "/api/devices/charted")
    /** A page of an installation as cards (the app's home: [MOBILE_PAGE]). */
    suspend fun dashboard(installationId: Long, page: String): DashboardView = read(Reads.dashboard(installationId, page))
    suspend fun saveDashboard(installationId: Long, page: String, layout: DashboardLayout): DashboardView =
        call(HttpMethod.Put, "/api/installations/$installationId/dashboard?page=$page", FzJson.encodeToString(DashboardLayout.serializer(), layout))
    /** The layout everyone sees on the page (administrators of the installation). */
    suspend fun saveDefaultDashboard(installationId: Long, page: String, layout: DashboardLayout): DashboardView =
        call(HttpMethod.Put, "/api/installations/$installationId/dashboard/default?page=$page", FzJson.encodeToString(DashboardLayout.serializer(), layout))
    suspend fun menu(installationId: Long): InstallationMenu = call(HttpMethod.Get, "/api/installations/$installationId/menu")
    /** A dashboard of the user's own, which no one else sees. */
    suspend fun addMyBoard(installationId: Long, board: MenuBoard): MenuItem =
        call(HttpMethod.Post, "/api/installations/$installationId/menu/mine/boards", FzJson.encodeToString(MenuBoard.serializer(), board))
    suspend fun updateMyBoard(installationId: Long, id: String, board: MenuBoard): MenuItem =
        call(HttpMethod.Put, "/api/installations/$installationId/menu/mine/boards/$id", FzJson.encodeToString(MenuBoard.serializer(), board))
    suspend fun deleteMyBoard(installationId: Long, id: String) = callUnit(HttpMethod.Delete, "/api/installations/$installationId/menu/mine/boards/$id")
    suspend fun resetDashboard(installationId: Long, page: String): DashboardView =
        call(HttpMethod.Delete, "/api/installations/$installationId/dashboard?page=$page")
    /** The folders and songs of the folder a module offers (none before Breezone 0.14). */
    suspend fun mediaFolder(module: String, path: String): MediaFolder =
        call(HttpMethod.Get, "/api/media/folder?module=${module.encodeURLParameter()}&path=${path.encodeURLParameter()}")
    /** The music of a service, at [path] (its root when empty), or what [query] finds in it. */
    suspend fun browse(deviceId: Long, path: String, query: String = ""): CatalogPage =
        call(HttpMethod.Get, "/api/devices/$deviceId/browse?path=${path.encodeURLParameter()}&q=${query.encodeURLParameter()}")

    /** Where a picture the server names is read: its own signed paths (`/media/…`) on it. */
    fun mediaUrl(url: String): String = if (url.startsWith("/")) "$base$url" else url

    suspend fun act(deviceId: Long, input: DeviceActionInput): DeviceView =
        call(HttpMethod.Post, "/api/devices/$deviceId/actions", FzJson.encodeToString(DeviceActionInput.serializer(), input))
    suspend fun activateScene(sourceId: Long, id: String) =
        callUnit(HttpMethod.Post, "/api/scenes/$sourceId/${id.encodeURLPathPart()}")
    suspend fun serverUpdate(): ServerUpdate = call(HttpMethod.Get, "/api/system/update")
    suspend fun control(zone: Zone, cmd: ZoneCommand): Zone =
        call(HttpMethod.Patch, zonePath(zone), FzJson.encodeToString(ZoneCommand.serializer(), cmd))

    suspend fun batch(actions: List<Action>): RunResult =
        call(HttpMethod.Post, "/api/control/batch", FzJson.encodeToString(BatchBody.serializer(), BatchBody(actions)))

    suspend fun history(zone: Zone, hours: Int): List<Reading> = read(Reads.history(zone, hours))
    /** How far back the history of a zone goes. */
    suspend fun historyRange(zone: Zone): HistoryRange = read(Reads.historyRange(zone))
    suspend fun daily(zone: Zone, days: Int): List<DayStats> = read(Reads.daily(zone, days))
    suspend fun trends(installationId: Long, hours: Int = 24): List<ZoneTrend> = read(Reads.trends(installationId, hours))
    suspend fun routines(): List<Routine> = read(Reads.routines)
    suspend fun createRoutine(input: RoutineInput): Routine =
        call(HttpMethod.Post, "/api/routines", FzJson.encodeToString(RoutineInput.serializer(), input))

    suspend fun updateRoutine(id: Long, input: RoutineInput): Routine =
        call(HttpMethod.Put, "/api/routines/$id", FzJson.encodeToString(RoutineInput.serializer(), input))

    suspend fun deleteRoutine(id: Long) = callUnit(HttpMethod.Delete, "/api/routines/$id")
    suspend fun runRoutine(id: Long): RunResult = call(HttpMethod.Post, "/api/routines/$id/run")
    /** Changes some of a device's settings: only the fields given (`null` clears one). */
    suspend fun updateDevice(id: Long, fields: JsonObject): DeviceView =
        call(HttpMethod.Put, "/api/devices/$id", FzJson.encodeToString(JsonObject.serializer(), fields))

    suspend fun timers(): List<Timer> = call(HttpMethod.Get, "/api/timers")
    suspend fun createTimer(input: TimerInput): Timer =
        call(HttpMethod.Post, "/api/timers", FzJson.encodeToString(TimerInput.serializer(), input))

    suspend fun cancelTimer(id: Long) = callUnit(HttpMethod.Delete, "/api/timers/$id")

    /** `rule`: an automation as `POST /api/automations` takes it. */
    suspend fun createAutomation(rule: JsonObject): Automation = call(HttpMethod.Post, "/api/automations", rule.toString())
    suspend fun automations(): List<Automation> = call(HttpMethod.Get, "/api/automations")
    suspend fun enableAutomation(id: Long, enabled: Boolean): Automation =
        call(HttpMethod.Put, "/api/automations/$id/enabled", FzJson.encodeToString(EnabledBody.serializer(), EnabledBody(enabled)))
    suspend fun runAutomation(id: Long): AutomationRunResult = call(HttpMethod.Post, "/api/automations/$id/run")
    suspend fun automationRuns(id: Long): List<AutomationRun> = call(HttpMethod.Get, "/api/automations/$id/runs")
    suspend fun automationSettings(): AutomationSettings = call(HttpMethod.Get, "/api/automations/settings")
    suspend fun unreadableAutomations(): List<UnreadableAutomation> = call(HttpMethod.Get, "/api/automations/unreadable")
    suspend fun presence(): Presence = call(HttpMethod.Get, "/api/presence")
    suspend fun setPresence(home: Boolean): Presence =
        call(HttpMethod.Put, "/api/presence", FzJson.encodeToString(PresenceBody.serializer(), PresenceBody(home)))
    suspend fun cloud(): CloudStatus = call(HttpMethod.Get, "/api/cloud")
    suspend fun cloudConnect(email: String, password: String, remember: Boolean): CloudResult =
        call(
            HttpMethod.Put,
            "/api/cloud",
            buildJsonObject {
                put("email", email.trim())
                put("password", password)
                put("remember", remember)
            }.toString(),
        )

    suspend fun cloudSync(): CloudResult = call(HttpMethod.Post, "/api/cloud/sync")

    /** Signs out the other devices of the user, not this one. */
    suspend fun changePassword(current: String, new: String) =
        callUnit(
            HttpMethod.Put,
            "/api/me/password",
            buildJsonObject {
                put("current_password", current)
                put("new_password", new)
            }.toString(),
        )

    /** The users of the server (administrators). */
    suspend fun users(): List<User> = call(HttpMethod.Get, "/api/users")

    /** Sets the password of a user (administrators): signs them out everywhere. */
    suspend fun setUserPassword(id: Long, password: String) =
        callUnit(HttpMethod.Put, "/api/users/$id", buildJsonObject { put("password", password) }.toString())

    /** What the server knows of the notifications on this phone; older servers answer 404. */
    suspend fun push(): PushView = call(HttpMethod.Get, "/api/push")

    /** [enabled]: null leaves it as it was (a renewed token). */
    suspend fun registerPush(platform: String, token: String, key: String, enabled: Boolean?): PushView = call(
        HttpMethod.Put,
        "/api/push",
        buildJsonObject {
            put("platform", platform)
            put("token", token)
            put("key", key)
            if (enabled != null) put("enabled", enabled)
        }.toString(),
    )

    suspend fun deletePush() = callUnit(HttpMethod.Delete, "/api/push")

    suspend fun testPush() = callUnit(HttpMethod.Post, "/api/push/test", "{}")

    /** Whether this phone tells the server its owner is home; older servers answer 404. */
    suspend fun phonePresence(): PhonePresenceView = call(HttpMethod.Get, "/api/presence/phone")

    /** The server looks for this phone at the address this request comes from. */
    suspend fun turnOnPhonePresence(): PhonePresenceView = call(HttpMethod.Put, "/api/presence/phone", "{}")

    /** This phone checked whether it is home. */
    suspend fun reportPhonePresence(report: PhoneReport): PhonePresenceView =
        call(HttpMethod.Post, "/api/presence/phone", FzJson.encodeToString(PhoneReport.serializer(), report))

    suspend fun turnOffPhonePresence() = callUnit(HttpMethod.Delete, "/api/presence/phone")

    suspend fun logout() {
        val refresh = refreshToken ?: return
        val _ = runCatching {
            http.request("$base/api/auth/logout") {
                method = HttpMethod.Post
                contentType(ContentType.Application.Json)
                setBody(buildJsonObject { put("refresh_token", refresh) }.toString())
            }
        }
    }

    fun live(): Flow<JsonObject> = if (base == DEMO_URL) DemoServer.live() else wsLive()

    private fun wsLive(): Flow<JsonObject> = callbackFlow {
        val wsUrl = base.replaceFirst("https://", "wss://").replaceFirst("http://", "ws://") + "/api/ws"
        val token = token()
        val job = launch {
            http.webSocket(wsUrl, request = { header(CLIENT_API_HEADER, CLIENT_API) }) {
                val auth = buildJsonObject {
                    put("type", "auth")
                    put("token", token)
                    put("lang", phoneLanguage())
                }
                send(Frame.Text(auth.toString()))
                for (frame in incoming) {
                    if (frame is Frame.Text) {
                        val text = frame.readText()
                        if (text != "pong") send(FzJson.parseToJsonElement(text).jsonObject)
                    }
                }
            }
            close()
        }
        job.invokeOnCompletion { cause -> if (cause != null) close(cause) }
        awaitClose { job.cancel() }
    }
}

@kotlinx.serialization.Serializable
private data class BatchBody(val actions: List<Action>)
