package com.breezone.app.ui.screens

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import com.breezone.app.data.BreezoneApi
import com.breezone.app.data.PhonePresenceView
import com.breezone.app.data.ServerState
import com.breezone.app.resources.*
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.stringResource

/** Whether this phone tells each server that its owner is home; hidden while no server knows how. */
@Composable
fun PhonePresenceCard(servers: List<ServerState>, api: (String) -> BreezoneApi?) {
    val views = remember { mutableStateMapOf<String, PhonePresenceView>() }
    var resumed by remember { mutableIntStateOf(0) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { resumed++ }
    servers.forEach { s ->
        LaunchedEffect(s.account.id, s.live, resumed) {
            try {
                api(s.account.id)?.phonePresence()?.let { views[s.account.id] = it }
            } catch (e: CancellationException) {
                throw e
            } catch (_: Exception) {
            }
        }
    }
    val shown = servers.filter { it.account.id in views }
    if (shown.isEmpty()) return
    SectionCard {
        SectionTitle(stringResource(Res.string.phone_presence_title), FzIcons.House)
        Muted(stringResource(Res.string.phone_presence_hint))
        shown.forEachIndexed { i, s ->
            if (i > 0) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            PhonePresenceServer(s, views.getValue(s.account.id), api, named = servers.size > 1) { views[s.account.id] = it }
        }
    }
}

@Composable
private fun PhonePresenceServer(server: ServerState, view: PhonePresenceView, api: (String) -> BreezoneApi?, named: Boolean, onChange: (PhonePresenceView) -> Unit) {
    val id = server.account.id
    val scope = rememberCoroutineScope()
    var busy by remember(id) { mutableStateOf(false) }
    var failure by remember(id, view) { mutableStateOf<String?>(null) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(if (named) server.account.label else stringResource(Res.string.phone_presence_switch), style = MaterialTheme.typography.titleSmall)
            val problem = failure
            val phone = view.phone
            when {
                problem != null -> Caption(problem, color = Fz.colors.warning, maxLines = 5)
                phone != null -> Caption(stringResource(Res.string.phone_presence_address, phone.address), maxLines = 3)
            }
        }
        Spacer(Modifier.size(12.dp))
        Switch(
            checked = view.phone != null,
            enabled = !busy,
            onCheckedChange = { wanted ->
                busy = true
                failure = null
                scope.launch {
                    try {
                        val a = checkNotNull(api(id))
                        if (wanted) {
                            onChange(a.turnOnPhonePresence())
                        } else {
                            a.turnOffPhonePresence()
                            onChange(PhonePresenceView())
                        }
                    } catch (e: CancellationException) {
                        throw e
                    } catch (e: Exception) {
                        failure = e.message?.replaceFirstChar { it.uppercase() }
                    } finally {
                        busy = false
                    }
                }
            },
        )
    }
}
