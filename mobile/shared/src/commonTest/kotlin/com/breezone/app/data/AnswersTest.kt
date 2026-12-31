package com.breezone.app.data

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.request
import io.ktor.client.statement.bodyAsText
import io.ktor.http.HttpStatusCode
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.io.buffered
import kotlinx.io.files.Path
import kotlinx.io.files.SystemFileSystem
import kotlinx.io.files.SystemTemporaryDirectory
import kotlinx.io.writeString
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlin.random.Random
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue
import kotlin.time.Duration.Companion.seconds

/** The last answers are shown at once, replaced by the new ones, and never outlive the session. */
class AnswersTest {
    private val cache = Path(SystemTemporaryDirectory, "breezone-test-${Random.nextLong().toULong()}")
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val range = Reads.energyRange
    private val sky = Reads.weather(1)

    @AfterTest
    fun clean() {
        scope.cancel()
        delete(cache)
    }

    private fun delete(path: Path) {
        if (!SystemFileSystem.exists(path)) return
        if (SystemFileSystem.metadataOrNull(path)?.isDirectory == true) SystemFileSystem.list(path).forEach(::delete)
        SystemFileSystem.delete(path)
    }

    private fun live(block: suspend CoroutineScope.() -> Unit) = runTest(timeout = 30.seconds) { withContext(Dispatchers.Default) { withTimeout(20.seconds, block) } }

    private fun weather(temp: Double) = FzJson.decodeFromString(WeatherView.serializer(), """{"sun":{"elevation":$temp}}""")

    @Test
    fun theLastAnswerComesFirstThenTheNewOne() = live {
        var n = 0
        val answers = Answers(scope, null) { EnergyRange("2026-12-0${++n}") }
        assertNull(answers.last(range))
        assertEquals(listOf("2026-12-01"), answers.read(range).toList().map { it.firstDay })
        assertEquals("2026-12-01", answers.last(range)?.firstDay)
        assertEquals(listOf("2026-12-01", "2026-12-02"), answers.read(range).toList().map { it.firstDay })
    }

    @Test
    fun aServerThatFailsLeavesTheLastAnswer() = live {
        var up = true
        val answers = Answers(scope, null) { if (up) EnergyRange("2026-12-01") else throw ApiException(500, "down") }
        answers.read(range).toList()
        up = false
        assertEquals(listOf("2026-12-01"), answers.read(range).toList().map { it.firstDay })
        assertEquals(emptyList(), answers.read(Reads.energyDays(7)).toList())
    }

    @Test
    fun onlyTheLastingOnesAreKeptForTheNextLaunch() = live {
        val before = Answers(scope, cache) { if (it == sky) weather(12.0) else EnergyRange("2026-12-01") }
        before.read(sky).toList()
        before.read(range).toList()
        val after = Answers(scope, cache) { throw ApiException(500, "down") }
        assertEquals(listOf(weather(12.0)), after.read(sky).toList())
        assertEquals(emptyList(), after.read(range).toList())
    }

    @Test
    fun aFileThatCannotBeReadIsAskedAgain() = live {
        Answers(scope, cache) { weather(12.0) }.read(sky).toList()
        SystemFileSystem.list(cache).forEach { f -> SystemFileSystem.sink(f).buffered().use { it.writeString("{\"sun\":") } }
        assertEquals(listOf(weather(13.0)), Answers(scope, cache) { weather(13.0) }.read(sky).toList())
    }

    @Test
    fun anInstallationNeverShowsTheAnswerOfAnother() = live {
        val answers = Answers(scope, cache) { throw ApiException(500, "down") }
        answers.keep(Reads.weather(1), weather(1.0))
        answers.keep(Reads.dashboard(1, MOBILE_PAGE), DashboardView())
        assertNull(answers.last(Reads.weather(2)))
        assertEquals(emptyList(), answers.read(Reads.weather(2)).toList())
        assertNull(answers.last(Reads.dashboard(2, MOBILE_PAGE)))
    }

    @Test
    fun anAnswerOnItsWayWhenOneSignsOutIsNotKept() = live {
        val asked = CompletableDeferred<Unit>()
        val answer = CompletableDeferred<WeatherView>()
        val answers = Answers(scope, cache) {
            asked.complete(Unit)
            answer.await()
        }
        val reading = scope.async { answers.read(sky).first() }
        asked.await()
        answers.forget()
        answer.complete(weather(12.0))
        kotlinx.coroutines.delay(300)
        reading.cancel()
        assertNull(answers.last(sky))
        assertFalse(SystemFileSystem.exists(cache))
    }

    @Test
    fun aServerIsKeptWhole() = live {
        val http = demoHttpClient()
        suspend fun <T> demo(path: String, of: KSerializer<T>): T = FzJson.decodeFromString(of, http.request(DEMO_URL + path).bodyAsText())
        val server = KeptServer(
            at = 1_798_000_000,
            installations = demo("/api/status", ListSerializer(Installation.serializer())),
            devices = demo("/api/devices", ListSerializer(DeviceView.serializer())),
            rooms = demo("/api/rooms", ListSerializer(Room.serializer())),
            scenes = demo("/api/scenes", ListSerializer(SceneView.serializer())),
            home = demo("/api/home/plan", HomePlanView.serializer()),
            devicesLoaded = true,
            menus = mapOf(1L to InstallationMenu(listOf(MenuItem("energy", hidden = true)))),
        )
        assertTrue(server.devices.isNotEmpty() && server.installations.isNotEmpty())
        Answers(scope, cache) { error("not asked") }.keepServer(server)
        assertEquals(server, Answers(scope, cache) { error("not asked") }.keptServer())
    }

    private class Store(vararg values: Pair<String, String>) : KeyValues {
        private val map = mutableMapOf(*values)
        override fun get(key: String) = map[key]
        override fun set(key: String, value: String) { map[key] = value }
        override fun remove(key: String) { map.remove(key) }
    }

    private val account = ServerAccount("s", "http://192.168.1.2", "Maison", "admin", refreshToken = "r")
    private val kept = KeptServer(
        at = 1_798_000_000, user = User(1, "admin", "admin"), installations = listOf(Installation(1, "Maison")),
        devices = listOf(DeviceView(id = 7, name = "Lampe")), devicesLoaded = true,
    )

    private fun hub(answer: suspend (String) -> Pair<HttpStatusCode, String>?): Hub {
        val http = HttpClient(MockEngine { request ->
            val (status, body) = answer(request.url.encodedPath) ?: throw kotlinx.io.IOException("unreachable")
            respond(body, status)
        })
        return Hub(http, Store("servers" to FzJson.encodeToString(ListSerializer(ServerAccount.serializer()), listOf(account))), scope, cache.toString())
    }

    private suspend fun keep() = Answers(scope, Path(cache, "answers", "s")) { error("not asked") }.keepServer(kept)

    private suspend fun Hub.state(of: (ServerState) -> Boolean) = servers.first { list -> list.any(of) }.single()

    @Test
    fun theHomeIsShownWhileTheServerIsOut() = live {
        keep()
        val hub = hub { null }
        val s = hub.state { it.loaded && it.error != null }
        assertEquals("Maison", s.installations.single().name)
        assertEquals(kept.at, s.asOf)
        assertEquals("Lampe", hub.devices.value["s"]?.devices?.single()?.name)
        hub.signOut("s")
        assertTrue(hub.server("s")!!.installations.isEmpty())
        assertNull(hub.devices.value["s"])
        assertFalse(SystemFileSystem.exists(Path(cache, "answers", "s")))
    }

    @Test
    fun whatTheServerAnswersReplacesWhatWasKept() = live {
        keep()
        val hub = hub { path ->
            HttpStatusCode.OK to when (path) {
                "/health" -> """{"version":"0.20.0","api_version":$CLIENT_API,"min_client_api":1}"""
                "/api/auth/refresh" -> """{"access_token":"a","refresh_token":"r2","expires_in":900,"user":{"id":1,"username":"admin","role":"admin"}}"""
                "/api/me" -> """{"id":1,"username":"admin","role":"admin"}"""
                "/api/status" -> """[{"id":1,"name":"Chalet"}]"""
                else -> return@hub HttpStatusCode.NotFound to "{}"
            }
        }
        val s = hub.state { it.installations.singleOrNull()?.name == "Chalet" }
        assertNull(s.asOf)
        assertNotNull(s.user)
    }

    @Test
    fun aSessionWithdrawnLeavesNothing() = live {
        keep()
        val hub = hub { path -> if (path == "/health") HttpStatusCode.OK to """{"version":"0.20.0","api_version":$CLIENT_API,"min_client_api":1}""" else HttpStatusCode.Unauthorized to "{}" }
        val s = hub.state { it.authRequired }
        assertTrue(s.installations.isEmpty())
        assertNull(hub.devices.value["s"])
        assertFalse(SystemFileSystem.exists(Path(cache, "answers", "s")))
    }
}
