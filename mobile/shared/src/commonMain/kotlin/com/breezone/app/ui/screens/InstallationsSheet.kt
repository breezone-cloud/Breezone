package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.breezone.app.data.CurrentInstallation
import com.breezone.app.data.Hub
import com.breezone.app.resources.Res
import com.breezone.app.resources.home_title
import com.breezone.app.resources.installation_not_reached
import com.breezone.app.ui.components.NoticeCard
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

/** The installations of every server, to go to another one from the home. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun InstallationsSheet(current: CurrentInstallation, onChoose: (String, Long) -> Unit, onReauth: (String) -> Unit, onDismiss: () -> Unit) {
    val hub = koinInject<Hub>()
    val servers by hub.servers.collectAsState()
    val sheet = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded))
    val scope = rememberCoroutineScope()
    val leave = { then: () -> Unit ->
        scope.launch { sheet.hide() }.invokeOnCompletion {
            onDismiss()
            if (it == null) then()
        }
        Unit
    }
    val names = servers.flatMap { s -> s.installations.map { it.name.lowercase() } }.toSet()
    val remote = servers.flatMap { it.remote }.distinctBy { it.cloudId }.filter { it.name.lowercase() !in names }
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = sheet) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(stringResource(Res.string.home_title), style = MaterialTheme.typography.titleLarge, modifier = Modifier.padding(start = 4.dp, bottom = 4.dp))
            serverNotices(servers) { id -> leave { onReauth(id) } }.forEach { n -> key(n.key) { NoticeCard(n) } }
            servers.forEach { s ->
                s.installations.forEach { inst ->
                    key(s.account.id, inst.id) {
                        val here = CurrentInstallation(s.account.id, inst.id) == current
                        InstallationRow(
                            name = inst.name,
                            detail = listOfNotNull(inst.location?.takeIf(String::isNotBlank), s.account.label.takeIf { servers.size > 1 }).joinToString(" · "),
                            icon = FzIcons.House,
                            selected = here,
                        ) { leave { if (!here) onChoose(s.account.id, inst.id) } }
                    }
                }
            }
            remote.forEach { r -> key(r.cloudId) { InstallationRow(r.name, stringResource(Res.string.installation_not_reached), FzIcons.CloudOff, selected = false, onClick = null) } }
        }
    }
}

@Composable
private fun InstallationRow(name: String, detail: String, icon: ImageVector, selected: Boolean, onClick: (() -> Unit)?) {
    val accent = if (selected) MaterialTheme.colorScheme.primary else Fz.colors.muted
    Row(
        Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(18.dp))
            .background(if (selected) accent.copy(alpha = 0.12f) else Fz.colors.card)
            .selectable(selected, enabled = onClick != null, role = Role.RadioButton) { onClick?.invoke() }
            .padding(12.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.size(40.dp).clip(RoundedCornerShape(14.dp)).background(accent.copy(alpha = 0.18f)), contentAlignment = Alignment.Center) {
            Icon(icon, null, Modifier.size(20.dp), tint = accent)
        }
        Column(Modifier.weight(1f)) {
            Text(name, style = MaterialTheme.typography.titleMedium, color = if (onClick == null) Fz.colors.muted else MaterialTheme.colorScheme.onSurface, maxLines = 1, overflow = TextOverflow.Ellipsis)
            if (detail.isNotEmpty()) Text(detail, style = MaterialTheme.typography.bodySmall, color = Fz.colors.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        if (selected) Icon(FzIcons.Check, null, Modifier.size(20.dp), tint = accent)
    }
}
