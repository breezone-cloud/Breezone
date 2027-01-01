package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.breezone.app.data.MenuBoard
import com.breezone.app.resources.Res
import com.breezone.app.resources.board_add
import com.breezone.app.resources.board_edit
import com.breezone.app.resources.board_mine_note
import com.breezone.app.resources.home_move_down
import com.breezone.app.resources.home_move_up
import com.breezone.app.resources.pages_note
import com.breezone.app.resources.settings_pages
import com.breezone.app.ui.components.IconBadge
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.stringResource
import kotlin.math.absoluteValue

/**
 * A page the installation has; [shown]: in the bar. Its words are the app's, or those of a module or a dashboard.
 * [board]: a dashboard of the user's own.
 */
data class PageChoice(val id: String, val label: StringResource?, val text: String?, val icon: ImageVector, val shown: Boolean, val route: Any, val board: MenuBoard? = null)

/** Every page of the installation: those of the bar are chosen and arranged here, and all are opened from here. */
@Composable
fun PagesScreen(
    pages: List<PageChoice>,
    onShow: (String, Boolean) -> Unit,
    onArrange: (List<String>) -> Unit,
    onOpen: (PageChoice) -> Unit,
    onSaveBoard: suspend (String?, MenuBoard) -> Boolean,
    onDeleteBoard: suspend (String) -> Boolean,
    onBack: () -> Unit,
) {
    val kept = pages.map { it.id }
    var ids by remember(kept) { mutableStateOf(kept) }
    var held by remember(kept) { mutableStateOf<String?>(null) }
    var pulled by remember { mutableFloatStateOf(0f) }
    var rowHeight by remember { mutableIntStateOf(0) }
    val gap = with(LocalDensity.current) { ROW_GAP.toPx() }
    val haptics = LocalHapticFeedback.current

    fun moved(id: String, by: Int): List<String>? {
        val from = ids.indexOf(id)
        return if (from < 0 || from + by !in ids.indices) null else ids.toMutableList().apply { add(from + by, removeAt(from)) }
    }

    fun pull(id: String, by: Float) {
        val step = rowHeight + gap
        pulled += by
        while (pulled.absoluteValue > step / 2) {
            val way = if (pulled > 0) 1 else -1
            ids = moved(id, way) ?: break
            pulled -= way * step
            haptics.performHapticFeedback(HapticFeedbackType.SegmentTick)
        }
        // The first and the last do not leave the list.
        if (moved(id, if (pulled > 0) 1 else -1) == null) pulled = 0f
    }

    var adding by remember { mutableStateOf(false) }
    var edited by remember { mutableStateOf<PageChoice?>(null) }
    if (adding) MyBoardDialog(null, onSave = { onSaveBoard(null, it) }, onDelete = { false }, onDismiss = { adding = false })
    edited?.let { p -> MyBoardDialog(p.board, onSave = { onSaveBoard(p.id, it) }, onDelete = { onDeleteBoard(p.id) }, onDismiss = { edited = null }) }

    Scaffold(topBar = { FzTopBar(stringResource(Res.string.settings_pages), null, onBack) }) { padding ->
        Column(
            Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(horizontal = 16.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Muted(stringResource(Res.string.pages_note))
            SectionCard {
                Column(verticalArrangement = Arrangement.spacedBy(ROW_GAP)) {
                    ids.mapNotNull { id -> pages.firstOrNull { it.id == id } }.forEach { p ->
                        key(p.id) {
                            PageRow(
                                p,
                                Modifier.onSizeChanged { rowHeight = it.height }
                                    .zIndex(if (held == p.id) 1f else 0f)
                                    .graphicsLayer { translationY = if (held == p.id) pulled else 0f },
                                onShow = { onShow(p.id, it) },
                                onOpen = { onOpen(p) },
                                onEdit = { edited = p }.takeIf { p.board != null },
                                onHold = { held = p.id; pulled = 0f },
                                onPull = { pull(p.id, it) },
                                onDrop = {
                                    held = null
                                    if (ids != kept) onArrange(ids)
                                },
                                onStep = { by -> moved(p.id, by)?.let(onArrange) != null },
                            )
                        }
                    }
                }
            }
            OutlinedButton(onClick = { adding = true }, modifier = Modifier.fillMaxWidth()) {
                Icon(FzIcons.Plus, null, Modifier.size(18.dp))
                Spacer(Modifier.size(8.dp))
                Text(stringResource(Res.string.board_add))
            }
            Muted(stringResource(Res.string.board_mine_note))
        }
    }
}

private val ROW_GAP = 10.dp

@Composable
private fun PageRow(
    p: PageChoice,
    modifier: Modifier,
    onShow: (Boolean) -> Unit,
    onOpen: () -> Unit,
    onEdit: (() -> Unit)?,
    onHold: () -> Unit,
    onPull: (Float) -> Unit,
    onDrop: () -> Unit,
    onStep: (Int) -> Boolean,
) {
    val name = p.label?.let { stringResource(it) } ?: p.text.orEmpty()
    val (up, down) = stringResource(Res.string.home_move_up) to stringResource(Res.string.home_move_down)
    val hold by rememberUpdatedState(onHold)
    val pull by rememberUpdatedState(onPull)
    val drop by rememberUpdatedState(onDrop)
    Row(
        modifier.fillMaxWidth().background(Fz.colors.card).clickable(onClick = onOpen).semantics {
            customActions = listOf(CustomAccessibilityAction(up) { onStep(-1) }, CustomAccessibilityAction(down) { onStep(1) })
        },
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(
            Modifier.size(32.dp, 48.dp).pointerInput(Unit) {
                detectVerticalDragGestures(onDragStart = { hold() }, onDragEnd = { drop() }, onDragCancel = { drop() }) { change, by ->
                    change.consume()
                    pull(by)
                }
            },
            contentAlignment = Alignment.CenterStart,
        ) { Icon(FzIcons.GripVertical, null, Modifier.size(20.dp), tint = Fz.colors.muted) }
        IconBadge(p.icon, MaterialTheme.colorScheme.primary, active = p.shown)
        Spacer(Modifier.size(12.dp))
        Text(name, Modifier.weight(1f), style = MaterialTheme.typography.titleSmall, maxLines = 1, overflow = TextOverflow.Ellipsis)
        onEdit?.let { IconButton(onClick = it) { Icon(FzIcons.Pencil, stringResource(Res.string.board_edit), Modifier.size(18.dp), tint = Fz.colors.muted) } }
        Switch(p.shown, onShow, Modifier.semantics { contentDescription = name })
    }
}
