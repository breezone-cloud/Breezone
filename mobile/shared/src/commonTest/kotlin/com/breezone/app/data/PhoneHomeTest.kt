package com.breezone.app.data

import io.ktor.client.HttpClient
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

private const val LAN = "http://192.168.1.10:8427"
private const val PUBLIC = "https://home.example.org"

private class FakeSystem(override val zones: Boolean = false) : HomePlatform {
    var address: String? = null
    var answers = mutableMapOf<String, String>()
    var allowed = true
    var stored: String? = null
    var watched: List<HomeLink> = emptyList()

    override suspend fun wifiAddress() = address
    override suspend fun readOnWifi(url: String) = answers[url]
    override fun zoneAllowed() = allowed
    override suspend fun askZone() = allowed
    override fun openSettings() = Unit
    override fun watch(links: List<HomeLink>) {
        watched = links
    }
    override fun read() = stored
    override fun write(links: String?) {
        stored = links
    }

    fun home() {
        address = "192.168.1.42"
        answers["$LAN/media/instance"] = "it"
    }

    fun elsewhere() {
        address = "192.168.1.42"
        answers["$LAN/media/instance"] = "another"
    }

    fun mobile() {
        address = null
        answers.clear()
    }
}

private class FakeHome(base: String = PUBLIC, var instance: String? = "it") {
    var lanUrl: String? = LAN
    var on = false
    var place: HomePlace? = HomePlace(45.9, 6.13)
    val reports = mutableListOf<PhoneReport>()
    val last get() = reports.last()

    val api = BreezoneApi(
        HttpClient(
            MockEngine { request ->
                when (request.method) {
                    HttpMethod.Put -> on = true
                    HttpMethod.Delete -> on = false
                    HttpMethod.Post -> reports += FzJson.decodeFromString(PhoneReport.serializer(), (request.body as TextContent).text)
                    else -> Unit
                }
                val view = PhonePresenceView(if (on) PhonePresence(there = reports.lastOrNull()?.home) else null, lanUrl, instance, place)
                respond(FzJson.encodeToString(PhonePresenceView.serializer(), view), HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json"))
            },
        ),
        ServerAccount(id = "s", url = base, username = "lea", label = "Maison"),
    ) {}.apply { seed(TokenPair(accessToken = "access", refreshToken = "refresh", expiresIn = 3600, user = User(1, "lea", "user"))) }
}

@OptIn(ExperimentalCoroutinesApi::class)
class PhoneHomeTest {
    private val system = FakeSystem()

    private fun state(live: Live = Live.Connecting) = ServerState(ServerAccount(id = "s", url = PUBLIC, username = "lea", label = "Maison"), live = live)

    private fun TestScope.phone(server: FakeHome, servers: MutableStateFlow<List<ServerState>> = MutableStateFlow(listOf(state())), system: FakeSystem = this@PhoneHomeTest.system) =
        PhoneHome(servers, { server.api }, system, CoroutineScope(backgroundScope.coroutineContext + UnconfinedTestDispatcher(testScheduler)))

    @Test
    fun homeIsWhereTheServerItselfAnswers() = runTest {
        val server = FakeHome()
        val phone = phone(server)
        system.home()
        phone.turnOn("s")
        assertEquals(PhoneReport(home = true, address = "192.168.1.42", zone = false), server.last)
        assertEquals(true, phone.views.value.getValue("s").phone?.there)
        // Another Wi-Fi with the same addresses: something answers there, not this server.
        system.elsewhere()
        phone.checkAll()
        assertEquals(PhoneReport(home = false, address = null, zone = false), server.last)
        system.mobile()
        phone.checkAll()
        assertEquals(false, server.last.home)
        // Without the address of the server, nothing can be told.
        server.lanUrl = null
        phone.checkAll()
        assertNull(server.last.home)
    }

    @Test
    fun reachedAtItsLocalAddressItIsHome() = runTest {
        val server = FakeHome(base = LAN)
        system.address = "192.168.1.42"
        phone(server).turnOn("s")
        assertEquals(true, server.last.home)
    }

    @Test
    fun anOlderServerIsNotTold() = runTest {
        val server = FakeHome(instance = null)
        val phone = phone(server)
        system.home()
        phone.turnOn("s")
        assertTrue(server.reports.isEmpty())
        assertTrue(phone.views.value.getValue("s").phone != null)
    }

    @Test
    fun theZoneTellsWhatTheWifiDoesNot() = runTest {
        val ios = FakeSystem(zones = true)
        val server = FakeHome()
        val phone = phone(server, system = ios)
        ios.home()
        phone.turnOn("s")
        assertFalse(server.last.zone)
        ios.allowed = false
        assertFalse(phone.setZone("s", true))
        ios.allowed = true
        assertTrue(phone.setZone("s", true))
        assertTrue(server.last.zone)
        assertEquals(45.9, ios.watched.single { it.watched }.latitude)
        // Not on the Wi-Fi yet, nor any more.
        ios.mobile()
        phone.zoneChanged("s", inside = true)
        assertEquals(true, server.last.home)
        phone.zoneChanged("s", inside = false)
        assertEquals(PhoneReport(home = false, address = null, zone = true), server.last)
        // The home moved on the map: what was said of the zone before no longer counts.
        server.place = HomePlace(46.0, 6.2)
        phone.checkAll()
        assertNull(server.last.home)
        assertEquals(46.0, ios.watched.single().latitude)
    }

    @Test
    fun aServerOfTheHomeNetworkKeepsCountingOnTheSilence() = runTest {
        val ios = FakeSystem(zones = true).apply { address = "192.168.1.42" }
        val server = FakeHome(base = LAN)
        val phone = phone(server, system = ios)
        phone.turnOn("s")
        phone.setZone("s", true)
        assertFalse(server.last.zone)
    }

    @Test
    fun turnedOffOrLeftNothingIsWatched() = runTest {
        val servers = MutableStateFlow(listOf(state()))
        val server = FakeHome()
        val phone = phone(server, servers)
        system.home()
        phone.turnOn("s")
        assertEquals(1, system.watched.size)
        phone.turnOff("s")
        assertTrue(system.watched.isEmpty() && system.stored == null && !server.on)
        phone.turnOn("s")
        servers.value = emptyList()
        assertTrue(system.watched.isEmpty() && system.stored == null)
    }

    @Test
    fun turnedOnByAnAdministratorItIsFoundWhenTheAppOpens() = runTest {
        val servers = MutableStateFlow(listOf(state()))
        val server = FakeHome().apply { on = true }
        phone(server, servers)
        system.home()
        servers.value = listOf(state(Live.Live))
        withContext(Dispatchers.Default) { withTimeout(5_000) { while (server.reports.isEmpty()) delay(10) } }
        assertEquals(true, server.last.home)
    }

    @Test
    fun theAddressesOfAHomeNetworkAreKnown() {
        listOf(LAN, "http://10.0.0.2", "https://172.20.1.1:443", "http://breezone.local:8427").forEach { assertTrue(onHomeNetwork(it), it) }
        listOf(PUBLIC, "https://172.32.0.1", "http://100.64.0.3", "https://1.2.3.4").forEach { assertFalse(onHomeNetwork(it), it) }
    }
}
