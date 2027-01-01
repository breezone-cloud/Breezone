package com.breezone.app.ui.home

import com.breezone.app.ui.unconfirmedNote
import com.breezone.app.data.Reads
import com.breezone.app.ui.rememberAnswer
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.breezone.app.data.BlockTypes
import com.breezone.app.data.DashboardBlock
import com.breezone.app.data.DashboardLayout
import com.breezone.app.data.Hub
import com.breezone.app.data.installation
import com.breezone.app.resources.*
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.screens.ConfirmDialog
import com.breezone.app.ui.screens.FzPullRefresh
import com.breezone.app.ui.screens.FzTopBar
import com.breezone.app.ui.screens.LocalCardFillsHeight
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.screens.rememberEnergy
import com.breezone.app.ui.theme.Fz
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

/** The cards that read the scenes of the modules: they are read with the devices then. */
private val SCENE_BLOCKS = setOf(BlockTypes.LIGHT_SCENES)

/**
 * A page of the app as cards each user arranges, apart from the web's (the server keeps them as
 * [page], one of the [com.breezone.app.data.MobilePages]); without any, [generated] (the page as
 * it was before it could be arranged). Without an installation, there is nowhere to keep a layout:
 * the page as it comes. [header] sits above the cards (buttons for all the devices of the page).
 */
@Composable
fun PageBoard(
    serverId: String,
    installationId: Long?,
    page: String,
    title: String,
    subtitle: String?,
    onBack: (() -> Unit)?,
    nav: HomeNav,
    generated: (HomeContext) -> List<DashboardBlock>,
    everyMs: Long = 5_000,
    /** The page as it comes reads the energy of the home (its cards are chosen from it). */
    readsEnergy: Boolean = false,
    actions: @Composable () -> Unit = {},
    header: (LazyListScope.(HomeContext) -> Unit)? = null,
    /** A dashboard added to the menu: the same on the web, filled for everyone by the administrators, or by the user when it is theirs. */
    own: Boolean = false,
) {
    val hub = koinInject<Hub>()
    val servers by hub.servers.collectAsState()
    val deviceStatus by hub.deviceStatus.collectAsState()
    val commandStatus by hub.commandStatus.collectAsState()
    val scope = rememberCoroutineScope()
    val inst = installationId?.let { servers.installation(serverId, it) }
    val serverDevices = installationDevices(serverId, installationId)

    var view by remember(serverId, installationId, page) { mutableStateOf(installationId?.let { hub.last(serverId, Reads.dashboard(it, page)) }) }
    var saved by remember(serverId, installationId, page) { mutableStateOf(view?.layout) }
    // Arranged only from what the server says now: another phone may have changed it.
    var loaded by remember(serverId, installationId, page) { mutableStateOf(installationId == null) }
    LaunchedEffect(serverId, installationId, page) {
        if (installationId == null) return@LaunchedEffect
        hub.read(serverId, Reads.dashboard(installationId, page)).collect {
            view = it
            saved = it.layout
        }
        // Not arranged over what could not be read, or was only kept: everyone would lose it.
        loaded = !own || (view != null && hub.server(serverId)?.asOf == null)
    }
    var draft by remember { mutableStateOf<List<DashboardBlock>?>(null) }
    var adding by remember { mutableStateOf(false) }
    var settingsOf by remember { mutableStateOf<String?>(null) }
    var resetting by remember { mutableStateOf(false) }

    val devices = remember(serverDevices, installationId) { serverDevices.devices.filter { d -> d.sourceId != null || d.installationId == installationId } }
    val routines by rememberAnswer(hub, serverId, Reads.routines, everyMs = 5 * 60_000L)
    val pages = remember(inst, serverDevices) { AppPage.of(PageContext(inst, serverDevices)) }
    val shownBlocks = draft ?: saved?.blocks
    val needsScenes = shownBlocks?.any { it.type in SCENE_BLOCKS } ?: true
    LaunchedEffect(serverId, everyMs, needsScenes) { hub.followDevices(serverId, everyMs = everyMs, withScenes = needsScenes) }
    val hidden = hiddenPages(serverId, installationId)
    // The same as long as nothing it holds changes: the cards are then left as they are.
    val bare = remember(hub, serverId, inst, devices, serverDevices, pages, routines, deviceStatus, commandStatus, nav, hidden) {
        HomeContext(
            hub = hub, serverId = serverId, installation = inst, devices = devices, rooms = serverDevices.rooms,
            server = serverDevices, pages = pages, live = null, day = null, weather = null,
            routines = routines, deviceStatus = deviceStatus, commandStatus = commandStatus, nav = nav,
            hidden = hidden,
        )
    }
    // The energy is read only while a card of the page shows it.
    val reads = { list: List<DashboardBlock> -> list.any { it.type in ENERGY_BLOCKS || it.type.startsWith("energy_") || it.type.startsWith("solar_") } }
    val needsEnergy = (draft != null || (shownBlocks?.let(reads) ?: (readsEnergy || reads(generated(bare)))))
    val (live, day) = if (needsEnergy) rememberEnergy(hub, serverId) else null to null
    val needsWeather = installationId != null && (draft != null || shownBlocks?.any { it.type == BlockTypes.WEATHER } == true)
    val weather = if (needsWeather) rememberAnswer(hub, serverId, Reads.weather(installationId), everyMs = 10 * 60_000L).value else null
    val ctx = remember(bare, live, day, weather) { bare.copy(live = live, day = day, weather = weather) }
    val blocks = shownBlocks ?: remember(ctx, generated) { generated(ctx) }
    val editing = draft != null
    val canArrange = installationId != null && inst != null && loaded

    if (adding) {
        AddBlockSheet(ctx, onDismiss = { adding = false }, first = page) { b ->
            draft = draft.orEmpty() + b
            adding = false
            if (BlockKind.of(b) in setOf(BlockKind.Room, BlockKind.Kind)) settingsOf = b.id
        }
    }
    draft?.firstOrNull { it.id == settingsOf }?.let { b ->
        BlockSettingsSheet(b, ctx, onDismiss = { settingsOf = null }) { next ->
            draft = draft.orEmpty().map { if (it.id == next.id) next else it }
            settingsOf = null
        }
    }
    if (resetting && installationId != null) {
        ConfirmDialog(
            title = stringResource(Res.string.page_reset_title),
            text = stringResource(Res.string.page_reset_text),
            confirm = stringResource(Res.string.home_reset),
            onConfirm = {
                resetting = false
                draft = null
                hub.launchAttempt(scope) {
                    view = hub.api(serverId)?.resetDashboard(installationId, page)
                    saved = view?.layout.takeIf { own }
                    view?.let { hub.keep(serverId, Reads.dashboard(installationId, page), it) }
                }
            },
            onDismiss = { resetting = false },
        )
    }

    Scaffold(topBar = {
        FzTopBar(title, subtitle, onBack, note = unconfirmedNote(servers.firstOrNull { it.account.id == serverId })) {
            if (editing && installationId != null) {
                if (!own || (view?.source == "mine" && view?.hasDefault == true)) IconButton(onClick = { resetting = true }) { Icon(FzIcons.RotateCcw, stringResource(Res.string.home_reset)) }
                IconButton(onClick = {
                    val next = DashboardLayout(blocks = draft.orEmpty())
                    draft = null
                    saved = next
                    hub.launchAttempt(scope) {
                        val api = hub.api(serverId)
                        val kept = if (own && view?.canSetDefault == true) api?.saveDefaultDashboard(installationId, page, next) else api?.saveDashboard(installationId, page, next)
                        view = kept ?: view
                        if (kept != null) hub.keep(serverId, Reads.dashboard(installationId, page), kept)
                    }
                }) { Icon(FzIcons.Check, stringResource(Res.string.home_done), tint = MaterialTheme.colorScheme.primary) }
            } else {
                actions()
                if (canArrange && !(own && blocks.isEmpty())) IconButton(onClick = { draft = blocks }) { Icon(FzIcons.Pencil, stringResource(Res.string.home_arrange)) }
            }
        }
    }) { padding ->
        FzPullRefresh({ hub.reload(serverId) }, Modifier.fillMaxSize(), top = padding.calculateTopPadding(), enabled = !editing) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = padding.calculateTopPadding() + 4.dp, bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (editing) {
                    item(key = "hint", contentType = "note") { Muted(stringResource(if (own) Res.string.board_arrange_hint else Res.string.home_arrange_hint)) }
                    val list = draft.orEmpty()
                    itemsIndexed(list, key = { _, b -> "edit-${b.id}" }, contentType = { _, _ -> "edit" }) { i, b ->
                        EditFrame(
                            b = b,
                            ctx = ctx,
                            first = i == 0,
                            last = i == list.lastIndex,
                            onMove = { by -> draft = list.toMutableList().apply { add((i + by).coerceIn(0, lastIndex), removeAt(i)) } },
                            onSize = { size -> draft = list.map { if (it.id == b.id) it.copy(size = size.wire) else it } },
                            onRemove = { draft = list.filterNot { it.id == b.id } },
                            onSettings = { settingsOf = b.id },
                        )
                    }
                    item(key = "add", contentType = "add") {
                        OutlinedButton(onClick = { adding = true }, modifier = Modifier.fillMaxWidth()) {
                            Icon(FzIcons.Plus, null, Modifier.size(18.dp))
                            Spacer(Modifier.width(8.dp))
                            Text(stringResource(Res.string.home_add_card))
                        }
                    }
                } else {
                    header?.invoke(this, ctx)
                    // The web has cards the app does not know: they take no room here.
                    val drawn = if (own) blocks.filter { BlockKind.of(it) != null } else blocks
                    if (own && loaded && blocks.isEmpty()) {
                        item(key = "empty", contentType = "note") {
                            Column(
                                Modifier.fillMaxWidth().padding(vertical = 48.dp),
                                horizontalAlignment = Alignment.CenterHorizontally,
                                verticalArrangement = Arrangement.spacedBy(16.dp),
                            ) {
                                Icon(FzIcons.LayoutDashboard, null, Modifier.size(40.dp), tint = Fz.colors.muted)
                                Muted(stringResource(Res.string.board_empty))
                                Button(onClick = {
                                    draft = emptyList()
                                    adding = true
                                }) { Text(stringResource(Res.string.home_add_card)) }
                            }
                        }
                    }
                    items(rows(drawn), key = { row -> row.first().id }, contentType = { row -> if (row.size == 2) "pair" else row.first().type }) { row ->
                        if (row.size == 1) {
                            BlockContent(row.first(), ctx, editing = false)
                        } else {
                            CompositionLocalProvider(LocalCardFillsHeight provides true) {
                                EqualPair(12.dp, { BlockContent(row[0], ctx, editing = false) }, { BlockContent(row[1], ctx, editing = false) })
                            }
                        }
                    }
                }
            }
        }
    }
}
