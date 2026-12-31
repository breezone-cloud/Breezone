package com.breezone.app.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.State
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import com.breezone.app.data.Hub
import com.breezone.app.data.Read
import com.breezone.app.data.ServerState
import com.breezone.app.resources.Res
import com.breezone.app.resources.state_as_of
import com.breezone.app.resources.state_updating
import kotlinx.coroutines.delay
import org.jetbrains.compose.resources.stringResource

/**
 * What a server last answered to [read], at once, then what it answers now, asked again [everyMs].
 * While [of] (what is looked at) stays the same, another [read] (another period) leaves the former
 * answer until its own comes.
 */
@Composable
internal fun <T : Any> rememberAnswer(hub: Hub, serverId: String, read: Read<T>?, everyMs: Long? = null, of: Any? = read): State<T?> {
    val answer = remember(serverId, of) { mutableStateOf(read?.let { hub.last(serverId, it) }) }
    LaunchedEffect(serverId, of, read) {
        if (read == null) return@LaunchedEffect
        hub.last(serverId, read)?.let { answer.value = it }
        while (true) {
            hub.read(serverId, read).collect { answer.value = it }
            delay(everyMs ?: break)
        }
    }
    return answer
}

/** Says that what is shown of a server is not confirmed; null when it is, or for the time of a usual answer. */
@Composable
internal fun unconfirmedNote(server: ServerState?): String? {
    val stale = server?.asOf != null
    var late by remember(server?.account?.id, stale) { mutableStateOf(false) }
    LaunchedEffect(server?.account?.id, stale) {
        if (!stale) return@LaunchedEffect
        delay(1_000)
        late = true
    }
    val asOf = server?.asOf ?: return null
    return when {
        !late -> null
        server.error != null -> stringResource(Res.string.state_as_of, relativeTime(asOf))
        else -> stringResource(Res.string.state_updating)
    }
}
