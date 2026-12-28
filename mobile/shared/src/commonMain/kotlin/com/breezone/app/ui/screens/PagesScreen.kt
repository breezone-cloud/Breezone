package com.breezone.app.ui.screens

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.breezone.app.resources.Res
import com.breezone.app.resources.pages_note
import com.breezone.app.resources.settings_pages
import com.breezone.app.ui.components.IconBadge
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.stringResource

/** A page the installation has; [shown]: in the bar. Its words are the app's, or those of a module or a dashboard. */
class PageChoice(val id: String, val label: StringResource?, val text: String?, val icon: ImageVector, val shown: Boolean, val route: Any)

/** Every page of the installation: those of the bar are chosen here, and all are opened from here. */
@Composable
fun PagesScreen(pages: List<PageChoice>, onShow: (String, Boolean) -> Unit, onOpen: (PageChoice) -> Unit, onBack: () -> Unit) {
    Scaffold(topBar = { FzTopBar(stringResource(Res.string.settings_pages), null, onBack) }) { padding ->
        Column(
            Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Muted(stringResource(Res.string.pages_note))
            SectionCard {
                pages.forEach { p ->
                    val name = p.label?.let { stringResource(it) } ?: p.text.orEmpty()
                    Row(Modifier.fillMaxWidth().clickable { onOpen(p) }, verticalAlignment = Alignment.CenterVertically) {
                        IconBadge(p.icon, MaterialTheme.colorScheme.primary, active = p.shown)
                        Spacer(Modifier.size(12.dp))
                        Text(name, Modifier.weight(1f), style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Switch(p.shown, { onShow(p.id, it) }, Modifier.semantics { contentDescription = name })
                    }
                }
            }
        }
    }
}
