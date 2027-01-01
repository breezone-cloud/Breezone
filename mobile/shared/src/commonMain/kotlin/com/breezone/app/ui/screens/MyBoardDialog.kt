package com.breezone.app.ui.screens

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import com.breezone.app.data.MenuBoard
import com.breezone.app.resources.Res
import com.breezone.app.resources.board_add
import com.breezone.app.resources.board_delete_text
import com.breezone.app.resources.board_delete_title
import com.breezone.app.resources.board_edit
import com.breezone.app.resources.board_name
import com.breezone.app.resources.common_add
import com.breezone.app.resources.common_cancel
import com.breezone.app.resources.common_delete
import com.breezone.app.resources.common_save
import com.breezone.app.ui.home.BOARD_ICONS
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.stringResource

private const val MAX_NAME = 60

/**
 * The name and the icon of a dashboard of the user's own, [board] when it exists already: it can
 * then be deleted. [onSave] and [onDelete] say whether it was done: the dialog stays open otherwise.
 */
@Composable
fun MyBoardDialog(board: MenuBoard?, onSave: suspend (MenuBoard) -> Boolean, onDelete: suspend () -> Boolean, onDismiss: () -> Unit) {
    var name by remember { mutableStateOf(board?.name.orEmpty()) }
    var icon by remember { mutableStateOf(board?.icon ?: BOARD_ICONS.keys.first()) }
    var busy by remember { mutableStateOf(false) }
    var deleting by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    fun run(block: suspend () -> Boolean) {
        busy = true
        scope.launch {
            if (block()) onDismiss()
            busy = false
        }
    }

    if (deleting) {
        ConfirmDialog(
            title = stringResource(Res.string.board_delete_title, board?.name.orEmpty()),
            text = stringResource(Res.string.board_delete_text),
            confirm = stringResource(Res.string.common_delete),
            onConfirm = {
                deleting = false
                run(onDelete)
            },
            onDismiss = { deleting = false },
        )
        return
    }
    AlertDialog(
        onDismissRequest = { if (!busy) onDismiss() },
        title = { Text(stringResource(if (board == null) Res.string.board_add else Res.string.board_edit)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
                OutlinedTextField(
                    name,
                    { name = it.take(MAX_NAME) },
                    label = { Text(stringResource(Res.string.board_name)) },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences, imeAction = ImeAction.Done),
                    modifier = Modifier.fillMaxWidth(),
                    shape = Fz.shapes.field,
                )
                FlowRow(
                    Modifier.selectableGroup(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    BOARD_ICONS.forEach { (id, look) ->
                        val chosen = id == icon
                        val color = if (chosen) MaterialTheme.colorScheme.primary else Fz.colors.muted
                        Surface(
                            modifier = Modifier.size(48.dp).selectable(chosen, role = Role.RadioButton) { icon = id },
                            shape = Fz.shapes.field,
                            color = MaterialTheme.colorScheme.surface.copy(alpha = 0f),
                            border = BorderStroke(1.dp, if (chosen) color else MaterialTheme.colorScheme.outlineVariant),
                        ) { Icon(look.icon, stringResource(look.label), Modifier.padding(13.dp), tint = color) }
                    }
                }
                if (board != null) {
                    TextButton(onClick = { deleting = true }, enabled = !busy) {
                        Text(stringResource(Res.string.common_delete), color = MaterialTheme.colorScheme.error)
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = { run { onSave(MenuBoard(name.trim(), icon)) } }, enabled = !busy && name.isNotBlank()) {
                Text(stringResource(if (board == null) Res.string.common_add else Res.string.common_save))
            }
        },
        dismissButton = { TextButton(onClick = onDismiss, enabled = !busy) { Text(stringResource(Res.string.common_cancel)) } },
    )
}
