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
import com.breezone.app.data.HomeLink
import com.breezone.app.data.PhoneHome
import com.breezone.app.data.PhonePresenceView
import com.breezone.app.data.ServerState
import com.breezone.app.data.onHomeNetwork
import com.breezone.app.resources.*
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.stringResource

/** Whether this phone tells each server that its owner is home; hidden while no server knows how. */
@Composable
fun PhonePresenceCard(home: PhoneHome, servers: List<ServerState>) {
    val views by home.views.collectAsState()
    val links by home.links.collectAsState()
    val shown = servers.filter { it.account.id in views }
    if (shown.isEmpty()) return
    SectionCard {
        SectionTitle(stringResource(Res.string.phone_presence_title), FzIcons.House)
        Muted(stringResource(if (home.zones) Res.string.phone_presence_hint_zone else Res.string.phone_presence_hint))
        shown.forEachIndexed { i, s ->
            if (i > 0) HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            PhonePresenceServer(home, s, views.getValue(s.account.id), links.firstOrNull { it.server == s.account.id }, named = servers.size > 1)
        }
    }
}

@Composable
private fun PhonePresenceServer(home: PhoneHome, server: ServerState, view: PhonePresenceView, link: HomeLink?, named: Boolean) {
    val id = server.account.id
    val scope = rememberCoroutineScope()
    var busy by remember(id) { mutableStateOf(false) }
    var failure by remember(id) { mutableStateOf<String?>(null) }
    fun act(block: suspend () -> Unit) {
        busy = true
        failure = null
        scope.launch {
            try {
                block()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                failure = e.message?.replaceFirstChar { it.uppercase() }
            } finally {
                busy = false
            }
        }
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(if (named) server.account.label else stringResource(Res.string.phone_presence_switch), style = MaterialTheme.typography.titleSmall)
            val problem = failure
            val phone = view.phone
            when {
                problem != null -> Caption(problem, color = Fz.colors.warning, maxLines = 5)
                phone == null -> Unit
                phone.there == true -> Caption(stringResource(Res.string.phone_presence_home), color = Fz.colors.success)
                view.instance != null && view.lanUrl == null && !onHomeNetwork(server.account.url) ->
                    Caption(stringResource(Res.string.phone_presence_no_lan), color = Fz.colors.warning, maxLines = 4)
                phone.there == false -> Caption(stringResource(Res.string.phone_presence_away))
                else -> Caption(stringResource(Res.string.phone_presence_unknown), maxLines = 3)
            }
        }
        Spacer(Modifier.size(12.dp))
        Switch(checked = view.phone != null, enabled = !busy, onCheckedChange = { wanted -> act { if (wanted) home.turnOn(id) else home.turnOff(id) } })
    }
    if (home.zones && view.phone != null && view.instance != null) {
        ZoneRow(home, server, view, link, busy) { on -> act { home.setZone(id, on) } }
    }
}

/** iOS tells the app when the phone leaves the home, even closed. */
@Composable
private fun ZoneRow(home: PhoneHome, server: ServerState, view: PhonePresenceView, link: HomeLink?, busy: Boolean, onChange: (Boolean) -> Unit) {
    // Read again when coming back from the settings of the phone.
    var resumed by remember { mutableIntStateOf(0) }
    LifecycleEventEffect(Lifecycle.Event.ON_RESUME) { resumed++ }
    val allowed = remember(resumed, busy) { home.zoneAllowed() }
    var asked by remember { mutableStateOf(false) }
    val on = link?.zone == true && allowed
    val blocked = !allowed && !busy && (asked || link?.zone == true)
    val unreachable = onHomeNetwork(server.account.url)
    val possible = view.place != null && !unreachable
    Row(verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(stringResource(Res.string.phone_presence_zone), style = MaterialTheme.typography.titleSmall)
            when {
                unreachable -> Caption(stringResource(Res.string.phone_presence_zone_local), maxLines = 4)
                view.place == null -> Caption(stringResource(Res.string.phone_presence_zone_place), maxLines = 4)
                blocked -> Caption(stringResource(Res.string.phone_presence_zone_blocked), color = Fz.colors.warning, maxLines = 4)
                else -> Caption(stringResource(Res.string.phone_presence_zone_hint), maxLines = 5)
            }
        }
        Spacer(Modifier.size(12.dp))
        Switch(
            checked = on,
            enabled = !busy && (on || possible),
            onCheckedChange = {
                asked = it
                onChange(it)
            },
        )
    }
    if (blocked && possible) TextButton(onClick = home::openSettings) { Text(stringResource(Res.string.push_settings)) }
}
