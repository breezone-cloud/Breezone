package com.breezone.app.data

import io.ktor.http.HttpMethod
import kotlinx.coroutines.test.runTest
import kotlinx.io.IOException
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertNull

class RetryTest {
    @Test
    fun aLostAnswerIsSentAgain() = runTest {
        var calls = 0
        val status = withRetry(delays = listOf(1, 1), status = { it }) {
            calls++
            if (calls == 1) throw IOException("lost")
            if (calls == 2) 503 else 200
        }
        assertEquals(listOf(3, 200), listOf(calls, status))
    }

    @Test
    fun aRefusalIsFinal() = runTest {
        var calls = 0
        val status = withRetry(delays = listOf(1, 1), status = { it }) { calls++; 422 }
        assertEquals(listOf(1, 422), listOf(calls, status))
    }

    @Test
    fun itStopsAfterTheLastTry() = runTest {
        var calls = 0
        assertFailsWith<IOException> { withRetry<Int>(delays = listOf(1, 1), status = { it }) { calls++; throw IOException("lost") } }
        assertEquals(3, calls)
        assertEquals(502, withRetry(delays = listOf(1), status = { it }) { 502 })
    }

    @Test
    fun onlyAnActionHasAKey() {
        val key = assertNotNull(actionKey(HttpMethod.Post))
        assertEquals(32, key.length)
        assertNotEquals(key, actionKey(HttpMethod.Put))
        assertNull(actionKey(HttpMethod.Get))
    }
}
