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
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.boolean
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

private class FakePhone(var keeps: Boolean = true) : PushPlatform {
    override val name = "android"
    override val available = true
    var stored: String? = null
    var token: String? = null
    private var drawn = 0
    private var keys = 0

    override suspend fun allowed() = true
    override fun openSettings() = Unit
    override suspend fun token() = token ?: "token-${++drawn}".also { token = it }
    override suspend fun release() {
        token = null
    }
    override fun randomKey() = ByteArray(32) { keys.toByte() }.also { keys++ }
    override fun read() = stored
    override fun write(links: String?) {
        if (keeps) stored = links
    }
}

/** What a Breezone server keeps of this phone. */
private class FakeServer(private val id: String) {
    var token: String? = null
    var key: String? = null
    var reference = "ref-$id"
    var receives = true
    var enabled: Boolean? = null

    val api = BreezoneApi(
        HttpClient(
            MockEngine { request ->
                when (request.method) {
                    HttpMethod.Put -> FzJson.parseToJsonElement((request.body as TextContent).text).jsonObject.let {
                        token = it.getValue("token").jsonPrimitive.content
                        key = it.getValue("key").jsonPrimitive.content
                        enabled = it["enabled"]?.jsonPrimitive?.boolean
                    }
                    HttpMethod.Delete -> token = null
                }
                val phone = if (token == null) "null" else """{"ref":"$reference","created_at":1,"last_sent_at":null,"last_error":null}"""
                respond("""{"available":true,"receives":$receives,"phone":$phone}""", HttpStatusCode.OK, headersOf(HttpHeaders.ContentType, "application/json"))
            },
        ),
        ServerAccount(id, "http://$id", id, "admin", refreshToken = "r"),
    ) {}.apply { seed(TokenPair("access", "r", 3600, User(1, "admin", "admin"))) }

    fun state(label: String = id) = ServerState(ServerAccount(id, "http://$id", label, "admin", refreshToken = "r"), live = Live.Live)
}

@OptIn(ExperimentalCoroutinesApi::class)
class PushTest {
    private val phone = FakePhone()
    private val house = FakeServer("house")
    private val office = FakeServer("office")
    private val apis = mapOf("house" to house.api, "office" to office.api)

    private fun TestScope.push(servers: MutableStateFlow<List<ServerState>>, links: PushLinks = PushLinks(phone)) =
        Push(servers, apis::get, links, phone, CoroutineScope(backgroundScope.coroutineContext + UnconfinedTestDispatcher(testScheduler)))

    // The requests of the mock engine run outside the test's virtual time.
    private suspend fun eventually(done: () -> Boolean) = withContext(Dispatchers.Default) { withTimeout(5_000) { while (!done()) delay(5) } }

    @Test
    fun eachServerHasItsOwnKeyAndIsNamedOnlyAmongSeveral() = runTest {
        val servers = MutableStateFlow(listOf(house.state("Maison")))
        val links = PushLinks(phone)
        val push = push(servers, links)
        val message = PushMessage("NAS", "Le NAS ne répond plus.")

        push.turnOn("house")
        assertEquals("NAS", links["house"]!!.title(message))

        servers.update { it + office.state("Bureau") }
        push.turnOn("office")
        assertEquals("NAS · Bureau", links.byReference("ref-office")!!.title(message))
        assertEquals("NAS · Maison", links.byReference("ref-house")!!.title(message))
        assertNotEquals(house.key, office.key)
        assertEquals(office.key, links.byReference("ref-office")!!.key)
        assertNull(links.byReference("ref-unknown"))
        // Kept from one launch to the next.
        assertEquals(links.all.value, PushLinks(phone).all.value)
    }

    @Test
    fun aRenewedTokenReachesTheServersThatWereOn() = runTest {
        push(MutableStateFlow(listOf(house.state(), office.state()))).run {
            turnOn("house")
            val key = house.key
            assertEquals(true, house.enabled)
            phone.token = "renewed"
            renewAll()
            assertEquals("renewed", house.token)
            assertEquals(key, house.key)
            assertNull(house.enabled, "an administrator may have switched them off")
            assertNull(office.token)
        }
    }

    @Test
    fun aServerThatForgotThisPhoneIsToldAgainOnceConnected() = runTest {
        val servers = MutableStateFlow(listOf(house.state()))
        val links = PushLinks(phone)
        push(servers, links).turnOn("house")
        servers.update { list -> list.map { it.copy(live = Live.Offline, authRequired = true) } }
        house.token = null
        house.reference = "ref-new"
        servers.update { list -> list.map { it.copy(live = Live.Live, authRequired = false) } }
        eventually { links.byReference("ref-new")?.server == "house" }
        assertEquals(phone.token, house.token)
    }

    @Test
    fun aServerLeftCannotReachThisPhoneAnyMore() = runTest {
        val servers = MutableStateFlow(listOf(house.state(), office.state()))
        val links = PushLinks(phone)
        push(servers, links).run {
            turnOn("house")
            turnOn("office")
        }
        val before = office.token
        servers.value = listOf(house.state())
        eventually { house.token != before }
        assertEquals(phone.token, house.token)
        assertEquals(listOf("house"), links.all.value.map { it.server })
    }

    @Test
    fun theLastServerTurnedOffGivesTheTokenUp() = runTest {
        val links = PushLinks(phone)
        push(MutableStateFlow(listOf(house.state())), links).run {
            turnOn("house")
            turnOff("house")
        }
        assertNull(house.token)
        assertNull(phone.token)
        assertNull(phone.stored)
        assertTrue(links.all.value.isEmpty())
    }

    @Test
    fun withoutAKeptKeyTheServerIsNotLeftSending() = runTest {
        phone.keeps = false
        val links = PushLinks(phone)
        val push = push(MutableStateFlow(listOf(house.state())), links)
        assertFailsWith<Throwable> { push.turnOn("house") }
        assertNull(house.token)
        assertTrue(links.all.value.isEmpty())
    }
}
