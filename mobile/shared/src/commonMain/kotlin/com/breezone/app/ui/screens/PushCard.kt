package com.breezone.app.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import com.breezone.app.data.ApiException
import com.breezone.app.data.BreezoneApi
import com.breezone.app.data.Push
import com.breezone.app.data.PushView
import com.breezone.app.data.ServerState
import com.breezone.app.resources.*
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.getString
import org.jetbrains.compose.resources.stringResource

/** The notifications of each server on this phone. [servers]: those this phone is signed in to. */
@Composable
fun PushCard(push: Push, servers: List<ServerState>, api: (String) -> BreezoneApi?, askPermission: suspend () -> Boolean) {
    var allowed by remember { mutableStateOf<Boolean?>(null) }
    var resumed by remember { mutableIntStateOf(0) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { resumed++ }
    LaunchedEffect(resumed) { allowed = push.allowed() }
    SectionCard {
        SectionTitle(stringResource(Res.string.push_title), FzIcons.Bell)
        Muted(stringResource(Res.string.push_hint))
        servers.forEachIndexed { i, s ->
            if (i > 0) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            PushServer(push, s, api, named = servers.size > 1, allowed = allowed, resumed = resumed) {
                askPermission().also { allowed = it }
            }
        }
        HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
        Caption(stringResource(Res.string.push_note))
    }
}

@Composable
private fun PushServer(push: Push, server: ServerState, api: (String) -> BreezoneApi?, named: Boolean, allowed: Boolean?, resumed: Int, ask: suspend () -> Boolean) {
    val id = server.account.id
    val links by push.all.collectAsState()
    val linked = links.any { it.server == id }
    val scope = rememberCoroutineScope()
    var view by remember(id) { mutableStateOf<PushView?>(null) }
    var tooOld by remember(id) { mutableStateOf(false) }
    var refused by remember(id) { mutableStateOf(false) }
    var busy by remember(id) { mutableStateOf(false) }
    var sent by remember(id) { mutableStateOf(false) }
    var failure by remember(id) { mutableStateOf<String?>(null) }

    suspend fun read() {
        try {
            view = api(id)?.push()
            tooOld = false
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            tooOld = (e as? ApiException)?.status == 404
        }
    }
    LaunchedEffect(id, server.live, resumed) { read() }

    fun act(block: suspend () -> Unit) {
        busy = true
        sent = false
        failure = null
        scope.launch {
            try {
                block()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                failure = getString(Res.string.push_error, e.message.orEmpty())
            } finally {
                busy = false
            }
        }
    }

    val muted = linked && view?.phone?.enabled == false
    val on = linked && allowed == true && !muted
    val blocked = allowed == false && (linked || refused)
    val notForThem = view?.receives == false
    val invited = view?.receives == true && !linked && server.user?.isAdmin == false
    val notSent = view?.available == false
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                if (named) Text(server.account.label, style = MaterialTheme.typography.titleSmall)
                else if (!notForThem) Text(stringResource(Res.string.push_switch), style = MaterialTheme.typography.titleSmall)
                val problem = failure ?: view?.phone?.lastError?.takeIf { on }?.let { stringResource(Res.string.push_failed, it) }
                when {
                    tooOld -> Caption(stringResource(Res.string.push_old), color = Fz.colors.warning, maxLines = 3)
                    notForThem -> Caption(stringResource(Res.string.push_admins), maxLines = 3)
                    notSent -> Caption(stringResource(Res.string.push_off), color = Fz.colors.warning, maxLines = 3)
                    blocked -> Caption(stringResource(Res.string.push_blocked), color = Fz.colors.warning, maxLines = 3)
                    muted && failure == null -> Caption(stringResource(Res.string.push_muted), maxLines = 3)
                    problem != null -> Caption(problem, color = Fz.colors.warning, maxLines = 4)
                    sent -> Caption(stringResource(Res.string.push_sent), color = Fz.colors.success)
                    invited -> Caption(stringResource(Res.string.push_invited), maxLines = 3)
                }
            }
            if (!notForThem) {
                Spacer(Modifier.size(12.dp))
                Switch(
                    checked = on,
                    enabled = !busy && (on || (view != null && !notSent)),
                    onCheckedChange = { wanted ->
                        act {
                            if (wanted) {
                                refused = !ask()
                                if (!refused) view = push.turnOn(id)
                            } else {
                                push.turnOff(id)
                                view = view?.copy(phone = null)
                            }
                        }
                    },
                )
            }
        }
        when {
            notForThem -> Unit
            blocked -> TextButton(onClick = push::openSettings) { Text(stringResource(Res.string.push_settings)) }
            on -> TextButton(
                enabled = !busy,
                onClick = {
                    act {
                        try {
                            api(id)?.testPush()
                            sent = true
                        } finally {
                            read()
                        }
                    }
                },
            ) { Text(stringResource(Res.string.push_test)) }
        }
    }
}
