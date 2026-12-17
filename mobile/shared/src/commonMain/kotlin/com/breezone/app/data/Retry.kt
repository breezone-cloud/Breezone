package com.breezone.app.data

import io.ktor.client.statement.HttpResponse
import io.ktor.http.HttpMethod
import kotlinx.coroutines.delay
import kotlinx.io.IOException
import kotlin.uuid.ExperimentalUuidApi
import kotlin.uuid.Uuid

/** The header carrying the key of an action: the server runs it once, whatever the tries. */
const val IDEMPOTENCY_HEADER = "Idempotency-Key"

/** Waits before each new try. */
val RETRY_DELAYS_MS = listOf(300L, 1_000L)

private val MUTATIONS = setOf(HttpMethod.Post, HttpMethod.Put, HttpMethod.Patch, HttpMethod.Delete)

/** A new key for an action, or none for a read. */
@OptIn(ExperimentalUuidApi::class)
fun actionKey(method: HttpMethod): String? = if (method in MUTATIONS) Uuid.random().toHexString() else null

/** The server could not do it now: tried again. */
private fun tryAgain(status: Int) = status in 502..504

/**
 * Sends, and sends again after a lost answer (no answer at all, or 502/503/504), at most
 * `delays.size` more times. A refusal (4xx) is final.
 */
suspend fun <T> withRetry(delays: List<Long> = RETRY_DELAYS_MS, status: (T) -> Int, send: suspend () -> T): T {
    var attempt = 0
    while (true) {
        val last = attempt >= delays.size
        try {
            val response = send()
            if (last || !tryAgain(status(response))) return response
        } catch (e: IOException) {
            if (last) throw e
        }
        delay(delays[attempt++])
    }
}

suspend fun withRetry(send: suspend () -> HttpResponse): HttpResponse = withRetry(status = { it.status.value }, send = send)
