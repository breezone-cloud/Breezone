package com.breezone.app.ui.home

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.SheetValue
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.material3.rememberSliderState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil3.compose.AsyncImage
import com.breezone.app.data.CatalogItem
import com.breezone.app.data.DeviceView
import com.breezone.app.data.MediaFolder
import com.breezone.app.data.MediaTrack
import com.breezone.app.data.TraitIds
import com.breezone.app.data.referenceText
import com.breezone.app.resources.*
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.screens.LightScenesRow
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource
import kotlin.math.roundToInt
import kotlin.random.Random

private fun letter(index: Int) = if (index == 0) "A" else "B"

private fun HomeContext.deckAct(d: DeviceView, action: String, params: JsonObject = JsonObject(emptyMap()), optimistic: JsonObject? = null) =
    hub.act(serverId, d, "audio.deck", action, params, optimistic)

/** Where a picture the server names is read from this phone. */
private fun HomeContext.picture(url: String?): String? = url?.takeIf { it.isNotEmpty() }?.let { hub.api(serverId)?.mediaUrl(it) ?: it }

/** The rooms that have speakers, each with its speakers (those of one stream: a browser is no room's). */
private fun HomeContext.speakerRooms(): List<Pair<com.breezone.app.data.Room, List<DeviceView>>> {
    val speakers = devices.filter { it.deviceKind == DeviceKind.Speaker && it.source != "breezone.node" && (it.st.int("streams") ?: 1) <= 1 }
    return rooms.mapNotNull { r -> speakers.filter { it.roomId == r.id }.takeIf { it.isNotEmpty() }?.let { r to it } }
}

/** What a deck plays, in words: its title (a file's without its extension), else its station. */
@Composable
private fun titleOf(s: JsonObject): String =
    s.text("title")?.replace(AUDIO_EXT, "")?.ifEmpty { null } ?: s.text("station")
        ?: stringResource(if (s.words("zone_speakers", true).isEmpty()) Res.string.ambiance_no_speaker else Res.string.ambiance_nothing)

private enum class Sheet { Rooms, Queue, Sound, Lights, Music }

/**
 * The ambience page on a phone: one deck at a time, as a player. The two tabs at the top tell what
 * each plays; a tap or a swipe goes to the other. The background takes the colour of the cover.
 */
@Composable
fun AmbiancePlayer(decks: List<DeviceView?>, ctx: HomeContext, module: String, contentPadding: PaddingValues) {
    val shown = decks.take(2)
    // Offered as soon as the page opens: by the time its rooms are shown, the server knows it.
    LaunchedEffect(ctx.serverId) { ctx.hub.phoneSpeaker(ctx.serverId) }
    val pager = rememberPagerState { shown.size }
    val scope = rememberCoroutineScope()
    // The colour of each cover, once read.
    val tints = remember { mutableStateMapOf<String, Color>() }
    val current = shown.getOrNull(pager.currentPage)
    val tint = current?.st?.text("art")?.let { tints[it] }
    val background by animateColorAsState(tint?.let { lerp(it, Color.Black, .45f) } ?: deckColor(pager.currentPage).copy(alpha = .22f).compositeOver(MaterialTheme.colorScheme.background), tween(700))
    Column(
        Modifier.fillMaxSize().background(Brush.verticalGradient(listOf(background, MaterialTheme.colorScheme.background)))
            .padding(top = contentPadding.calculateTopPadding()),
    ) {
        Row(Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp).clip(RoundedCornerShape(16.dp)).background(Color.Black.copy(alpha = .22f)).padding(4.dp)) {
            shown.forEachIndexed { i, d ->
                val on = pager.currentPage == i
                Row(
                    Modifier.weight(1f).clip(RoundedCornerShape(12.dp)).background(if (on) Color.White.copy(alpha = .12f) else Color.Transparent)
                        .clickable { scope.launch { pager.animateScrollToPage(i) } }.padding(horizontal = 10.dp, vertical = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        letter(i), fontSize = 11.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onPrimary,
                        modifier = Modifier.clip(RoundedCornerShape(6.dp)).background(deckColor(i)).padding(horizontal = 6.dp, vertical = 1.dp),
                    )
                    Text(
                        d?.let { titleOf(it.st) } ?: "—", fontSize = 13.sp, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Normal,
                        color = if (on) MaterialTheme.colorScheme.onSurface else Fz.colors.muted, maxLines = 1, overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
        HorizontalPager(pager, Modifier.fillMaxWidth().weight(1f), beyondViewportPageCount = 1) { i ->
            val d = shown[i]
            if (d != null) DeckScreen(d, shown.getOrNull(1 - i), i, ctx, module) { art, color -> tints[art] = color }
        }
    }
}

private fun Color.compositeOver(under: Color): Color {
    val a = alpha
    return Color(red * a + under.red * (1 - a), green * a + under.green * (1 - a), blue * a + under.blue * (1 - a))
}

/** A deck as a player: its cover, where it is, what it plays and where, its transport, its volume and its tools. */
@Composable
private fun DeckScreen(d: DeviceView, other: DeviceView?, index: Int, ctx: HomeContext, module: String, onTint: (String, Color) -> Unit) {
    val s = d.st
    val color = deckColor(index)
    val usable = d.usable
    val playing = s.flag("playing")
    val zone = s.words("zone_speakers", true)
    val duration = s.int("track_duration")
    val at = position(s.int("track_position"), playing && d.available)
    var sheet by remember { mutableStateOf<Sheet?>(null) }
    val mine = s.words("rooms", true)
    val played = ctx.speakerRooms().filter { it.first.id.toString() in mine }
    val phone = remember(ctx.serverId) { ctx.hub.phoneSpeaker(ctx.serverId) }?.let { p -> ctx.server.devices.firstOrNull { it.referenceText() == p.id }?.name }
    val thisPhone = stringResource(Res.string.ambiance_this_phone)
    val where = played.joinToString(" + ") { it.first.name }.ifEmpty { zone.joinToString(" + ") { if (it == phone) thisPhone else it } }
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 12.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        BoxWithConstraints(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
            val side = minOf(maxWidth, 420.dp)
            Box(
                Modifier.size(side).clip(RoundedCornerShape(22.dp))
                    .background(Brush.radialGradient(listOf(color.copy(alpha = .7f), color.copy(alpha = .12f).compositeOver(Fz.colors.card))))
                    .clickable { sheet = Sheet.Music },
                contentAlignment = Alignment.Center,
            ) {
                Icon(FzIcons.Disc3, stringResource(Res.string.ambiance_tool_music), Modifier.size(56.dp), tint = Color.White.copy(alpha = .6f))
                val art = s.text("art")?.takeIf { it.isNotEmpty() }
                if (art != null) {
                    AsyncImage(
                        ctx.picture(art), null, Modifier.matchParentSize(), contentScale = ContentScale.Crop,
                        onSuccess = { r -> r.result.image.meanColor()?.let { onTint(art, it) } },
                    )
                }
            }
        }
        Waveform(s.text("title") ?: s.text("station") ?: "", at, duration, color, usable) { ctx.deckAct(d, "seek", buildJsonObject { put("position", it) }) }
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            s.text("artist")?.takeIf { it.isNotEmpty() }?.let { Text(it, fontSize = 15.sp, color = MaterialTheme.colorScheme.onSurface.copy(alpha = .85f), maxLines = 1, overflow = TextOverflow.Ellipsis) }
            Text(titleOf(s), fontSize = 22.sp, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center, maxLines = 2, overflow = TextOverflow.Ellipsis)
            s.text("album")?.takeIf { it.isNotEmpty() }?.let { Text(it, fontSize = 14.sp, color = Fz.colors.muted, maxLines = 1, overflow = TextOverflow.Ellipsis) }
            s.text("station")?.takeIf { s.text("title") != null && it.isNotEmpty() }?.let { Text(it, fontSize = 14.sp, color = Fz.colors.muted, maxLines = 1) }
        }
        Row(
            Modifier.clip(CircleShape).border(1.dp, color, CircleShape).clickable { sheet = Sheet.Rooms }.padding(horizontal = 12.dp, vertical = 6.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Icon(FzIcons.Speaker, null, Modifier.size(15.dp), tint = color)
            Text(where.ifEmpty { stringResource(Res.string.ambiance_choose_room) }, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.widthIn(max = 240.dp))
            Icon(FzIcons.ChevronDown, null, Modifier.size(14.dp), tint = color)
        }
        val shuffle = s.text("shuffle")?.toBooleanStrictOrNull()
        val repeat = s.text("repeat")
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(if (shuffle != null) 14.dp else 28.dp)) {
            if (shuffle != null) {
                ModeButton(FzIcons.Shuffle, stringResource(Res.string.ambiance_shuffle), shuffle, color, usable) {
                    ctx.deckAct(d, "play_mode", buildJsonObject { put("shuffle", !shuffle) }, buildJsonObject { put("shuffle", !shuffle) })
                }
            }
            Icon(FzIcons.SkipBack, stringResource(Res.string.ambiance_previous), Modifier.size(48.dp).clip(CircleShape).clickable(enabled = usable) { ctx.deckAct(d, "previous") }.padding(10.dp))
            Box(
                Modifier.size(76.dp).clip(CircleShape).background(color.copy(alpha = if (usable && zone.isNotEmpty()) 1f else .4f))
                    .clickable(enabled = usable && zone.isNotEmpty()) { ctx.deckAct(d, "set", buildJsonObject { put("playing", !playing) }, buildJsonObject { put("playing", !playing) }) },
                contentAlignment = Alignment.Center,
            ) {
                Icon(if (playing) FzIcons.Pause else FzIcons.Play, stringResource(if (playing) Res.string.ambiance_pause else Res.string.ambiance_play), Modifier.size(32.dp), tint = MaterialTheme.colorScheme.onPrimary)
            }
            Icon(FzIcons.SkipForward, stringResource(Res.string.ambiance_next), Modifier.size(48.dp).clip(CircleShape).clickable(enabled = usable) { ctx.deckAct(d, "next") }.padding(10.dp))
            if (repeat != null) {
                val next = when (repeat) { "off" -> "all"; "all" -> "one"; else -> "off" }
                ModeButton(if (repeat == "one") FzIcons.Repeat1 else FzIcons.Repeat, stringResource(Res.string.ambiance_repeat), repeat != "off", color, usable) {
                    ctx.deckAct(d, "play_mode", buildJsonObject { put("repeat", next) }, buildJsonObject { put("repeat", next) })
                }
            }
        }
        Volume(s.int("volume") ?: 0, color, usable) { v -> ctx.deckAct(d, "set", buildJsonObject { put("volume", v) }, buildJsonObject { put("volume", v) }) }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceEvenly) {
            Tool(FzIcons.ListMusic, stringResource(Res.string.ambiance_tool_queue)) { sheet = Sheet.Queue }
            Tool(FzIcons.Speaker, stringResource(Res.string.ambiance_tool_rooms)) { sheet = Sheet.Rooms }
            Tool(FzIcons.Music, stringResource(Res.string.ambiance_tool_music)) { sheet = Sheet.Music }
            Tool(FzIcons.SlidersHorizontal, stringResource(Res.string.ambiance_tool_sound)) { sheet = Sheet.Sound }
            if (s.words("lights", true).isNotEmpty()) Tool(FzIcons.Lightbulb, stringResource(Res.string.ambiance_tool_lights)) { sheet = Sheet.Lights }
        }
    }
    sheet?.let { open ->
        PlayerSheet({ sheet = null }) {
            when (open) {
                Sheet.Rooms -> RoomsSheet(d, other, index, ctx)
                Sheet.Queue -> {
                    SheetTitle(stringResource(Res.string.ambiance_queue_title, letter(index)))
                    QueueList(s.words("queue"), s.int("track"), playing, color, usable) { n -> ctx.deckAct(d, "play_track", buildJsonObject { put("track", n) }) }
                }
                Sheet.Sound -> SoundSheet(d, index, ctx)
                Sheet.Lights -> LightsSheet(d, index, ctx)
                Sheet.Music -> MusicSheet(d, index, ctx, module) { sheet = null }
            }
        }
    }
}

@Composable
private fun ModeButton(icon: ImageVector, label: String, on: Boolean, color: Color, enabled: Boolean, onClick: () -> Unit) {
    Icon(
        icon, label,
        Modifier.size(40.dp).clip(CircleShape).clickable(enabled = enabled, onClick = onClick).padding(9.dp),
        tint = if (on) color else MaterialTheme.colorScheme.onSurface.copy(alpha = .55f),
    )
}

@Composable
private fun Tool(icon: ImageVector, label: String, onClick: () -> Unit) {
    Icon(icon, label, Modifier.size(48.dp).clip(CircleShape).clickable(onClick = onClick).padding(12.dp), tint = MaterialTheme.colorScheme.onSurface.copy(alpha = .85f))
}

/** A slider whose value is sent once let go; [shown] tells the value while it moves. */
@Composable
private fun CommitSlider(value: Int, range: IntRange, color: Color, enabled: Boolean, modifier: Modifier, shown: (Int) -> Unit = {}, onCommit: (Int) -> Unit) {
    val state = rememberSliderState(value.toFloat(), trackRange = range.first.toFloat()..range.last.toFloat())
    var dragging by remember { mutableStateOf(false) }
    LaunchedEffect(value) { if (!dragging) state.value = value.toFloat() }
    LaunchedEffect(state) { snapshotFlow { state.value.roundToInt() }.collectLatest(shown) }
    Slider(
        state = state, modifier = modifier, enabled = enabled,
        onValueChange = { dragging = true; state.value = it },
        onValueChangeFinished = {
            dragging = false
            state.value.roundToInt().let { if (it != value) onCommit(it) }
        },
        colors = SliderDefaults.colors(thumbColor = Color.White, activeTrackColor = color, inactiveTrackColor = Color.White.copy(alpha = .16f)),
    )
}

/** The volume of the deck, sent when let go. */
@Composable
private fun Volume(value: Int, color: Color, enabled: Boolean, onCommit: (Int) -> Unit) {
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Icon(FzIcons.Volume2, stringResource(Res.string.ambiance_volume), Modifier.size(20.dp), tint = Fz.colors.muted)
        CommitSlider(value, 0..100, color, enabled, Modifier.weight(1f), onCommit = onCommit)
    }
}

/**
 * Where the deck is in its track, as bars (Sonos does not give the sound itself: their heights are
 * drawn from the title). A tap or a drag goes elsewhere, sent once let go.
 */
@Composable
private fun Waveform(seed: String, at: Int?, duration: Int?, color: Color, enabled: Boolean, onSeek: (Int) -> Unit) {
    var draft by remember { mutableStateOf<Float?>(null) }
    val length = duration?.takeIf { it > 0 && at != null }
    val now = at ?: 0
    val known = length != null
    val total = length ?: 1
    val shown = draft ?: if (known) (now.toFloat() / total).coerceIn(0f, 1f) else 0f
    val rest = Color.White.copy(alpha = .22f)
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(if (known) clock(draft?.let { (it * total).roundToInt() } ?: now) else "", fontSize = 12.sp, color = Fz.colors.muted, modifier = Modifier.width(36.dp))
        Box(
            Modifier.weight(1f).height(44.dp)
                .pointerInput(known, enabled, total) {
                    if (!known || !enabled) return@pointerInput
                    detectTapGestures { p -> onSeek(((p.x / size.width).coerceIn(0f, 1f) * total).roundToInt()) }
                }
                .pointerInput(known, enabled, total) {
                    if (!known || !enabled) return@pointerInput
                    detectHorizontalDragGestures(
                        onDragEnd = { draft?.let { onSeek((it * total).roundToInt()) }; draft = null },
                        onDragCancel = { draft = null },
                    ) { change, _ -> draft = (change.position.x / size.width).coerceIn(0f, 1f) }
                }
                .drawWithCache {
                    val step = 5.dp.toPx()
                    val bar = 3.dp.toPx()
                    val count = (size.width / step).toInt().coerceAtLeast(1)
                    val random = Random(seed.hashCode())
                    val heights = List(count) { .25f + .75f * random.nextFloat() }
                    onDrawBehind {
                        heights.forEachIndexed { i, h ->
                            val x = i * step
                            val height = size.height * h
                            drawRoundRect(if (x / size.width < shown) color else rest, Offset(x, (size.height - height) / 2f), Size(bar, height), CornerRadius(bar / 2f))
                        }
                    }
                },
        )
        Text(if (known) clock(total) else "", fontSize = 12.sp, color = Fz.colors.muted, modifier = Modifier.width(36.dp), textAlign = TextAlign.End)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun PlayerSheet(onDismiss: () -> Unit, content: @Composable () -> Unit) {
    ModalBottomSheet(onDismiss, sheetState = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded)), containerColor = MaterialTheme.colorScheme.background) {
        Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp).padding(bottom = 24.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) { content() }
    }
}

@Composable
private fun SheetTitle(text: String) {
    Text(text, fontSize = 18.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(bottom = 4.dp))
}

/** The rooms a deck plays in: a switch each; a room the other deck plays in is taken from it. */
@Composable
private fun RoomsSheet(d: DeviceView, other: DeviceView?, index: Int, ctx: HomeContext) {
    val color = deckColor(index)
    val mine = d.st.words("rooms", true)
    val theirs = other?.st?.words("rooms", true).orEmpty()
    val rooms = ctx.speakerRooms()
    SheetTitle(stringResource(Res.string.ambiance_rooms_title))
    if (rooms.isEmpty()) Muted(stringResource(Res.string.ambiance_no_room))
    rooms.forEach { (room, speakers) ->
        val id = room.id.toString()
        val on = id in mine
        val taken = !on && id in theirs
        val toggle = { ctx.deckAct(d, "toggle_room", buildJsonObject { put("room", room.id) }) }
        Row(Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(room.name, fontSize = 17.sp)
                val names = speakers.joinToString(" + ") { it.name }
                Text(if (taken) stringResource(Res.string.ambiance_on_other, names, letter(1 - index)) else names, fontSize = 13.sp, color = if (taken) deckColor(1 - index) else Fz.colors.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (taken) {
                OutlinedButton(onClick = { toggle() }, enabled = d.usable) { Text(stringResource(Res.string.ambiance_take)) }
            } else {
                Switch(on, { toggle() }, enabled = d.usable, colors = SwitchDefaults.colors(checkedTrackColor = color))
            }
        }
    }
    PhoneRow(d, color, ctx)
}

/** This phone as a speaker of the deck, at the end of its rooms. */
@Composable
private fun PhoneRow(d: DeviceView, color: Color, ctx: HomeContext) {
    val speaker = remember(ctx.serverId) { ctx.hub.phoneSpeaker(ctx.serverId) } ?: return
    val name = ctx.server.devices.firstOrNull { it.referenceText() == speaker.id }?.name
    val on = name != null && name in d.st.words("zone_speakers", true)
    Row(Modifier.fillMaxWidth().heightIn(min = 60.dp).padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(stringResource(Res.string.ambiance_this_phone), fontSize = 17.sp)
            Text(stringResource(Res.string.ambiance_this_phone_hint), fontSize = 13.sp, color = Fz.colors.muted)
        }
        Switch(on, { ctx.hub.togglePhone(ctx.serverId, d) }, enabled = d.usable, colors = SwitchDefaults.colors(checkedTrackColor = color))
    }
}

/** The sound of every speaker of the deck: bass, treble, loudness. */
@Composable
private fun SoundSheet(d: DeviceView, index: Int, ctx: HomeContext) {
    val s = d.st
    val color = deckColor(index)
    val ok = d.usable && s.words("zone_speakers", true).isNotEmpty()
    SheetTitle(stringResource(Res.string.ambiance_sound_title, letter(index)))
    listOf(Res.string.ambiance_bass to "bass", Res.string.ambiance_treble to "treble").forEach { (label, key) ->
        val value = s.int(key) ?: 0
        var v by remember(value) { mutableStateOf(value) }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(stringResource(label), Modifier.width(72.dp))
            CommitSlider(value, -10..10, color, ok, Modifier.weight(1f), shown = { v = it }) { ctx.deckAct(d, "tone", buildJsonObject { put(key, it) }) }
            Text("${if (v > 0) "+" else ""}$v", Modifier.width(36.dp), textAlign = TextAlign.End)
        }
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(stringResource(Res.string.ambiance_loudness), Modifier.weight(1f))
        Switch(s.flag("loudness"), { v -> ctx.deckAct(d, "tone", buildJsonObject { put("loudness", v) }) }, enabled = ok, colors = SwitchDefaults.colors(checkedTrackColor = color))
    }
}

/** The lights that follow the deck, and the scenes of the lights. */
@Composable
private fun LightsSheet(d: DeviceView, index: Int, ctx: HomeContext) {
    val s = d.st
    val color = deckColor(index)
    val own = s.words("deck_lights", true)
    SheetTitle(stringResource(Res.string.ambiance_lights_title, letter(index)))
    Row(verticalAlignment = Alignment.CenterVertically) {
        Text(stringResource(Res.string.ambiance_lights_sync), Modifier.weight(1f))
        Switch(s.flag("sync"), { v -> ctx.deckAct(d, "set_lights", buildJsonObject { put("sync", v) }, buildJsonObject { put("sync", v) }) }, enabled = d.usable, colors = SwitchDefaults.colors(checkedTrackColor = color))
    }
    s.words("lights", true).forEach { name ->
        Row(Modifier.fillMaxWidth().heightIn(min = 48.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(FzIcons.Lightbulb, null, Modifier.size(18.dp), tint = if (name in own) color else Fz.colors.muted)
            Spacer(Modifier.width(10.dp))
            Text(name, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
            Switch(name in own, { ctx.deckAct(d, "toggle_light", buildJsonObject { put("light", name) }) }, enabled = d.usable, colors = SwitchDefaults.colors(checkedTrackColor = color))
        }
    }
    Spacer(Modifier.height(4.dp))
    LightScenesRow(ctx.serverId, ctx.server)
}

// ---------------------------------------------------------------------------------------------
// The music to play
// ---------------------------------------------------------------------------------------------

private const val ALBUMS = "albums"
private const val FAVORITES = "favorites"

/** What is read where the user is, in a catalogue: its path, its title, what plays it whole. */
private data class Place(val path: String, val title: String, val uri: String? = null)

/**
 * The music a deck plays: the albums of the folder the module offers, each catalogue (Spotify,
 * Plex…) and the favourites of the speakers. A tap on an album opens it; « Tout jouer », or a track,
 * plays at once and closes the sheet.
 */
@Composable
private fun MusicSheet(d: DeviceView, index: Int, ctx: HomeContext, module: String, onPlayed: () -> Unit) {
    val color = deckColor(index)
    var root by remember(module) { mutableStateOf<MediaFolder?>(null) }
    LaunchedEffect(module, ctx.serverId) {
        root = try {
            ctx.hub.api(ctx.serverId)?.mediaFolder(module, "")
        } catch (e: CancellationException) {
            throw e
        } catch (_: Exception) {
            null
        }
    }
    val catalogs = (ctx.devices + ctx.server.devices).distinctBy { it.id }.filter { it.has(TraitIds.MEDIA_CATALOG) && it.available }
    val sources = buildList {
        if (root?.configured == true) add(ALBUMS to stringResource(Res.string.ambiance_albums))
        catalogs.forEach { add(it.id.toString() to it.name) }
        add(FAVORITES to stringResource(Res.string.ambiance_favorites))
    }
    var chosen by remember { mutableStateOf<String?>(null) }
    val source = chosen?.takeIf { c -> sources.any { it.first == c } } ?: sources.first().first
    Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        sources.forEach { (id, label) ->
            val on = id == source
            Text(
                label, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, color = if (on) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurface,
                modifier = Modifier.clip(CircleShape).background(if (on) color else Color.Transparent).border(1.dp, if (on) Color.Transparent else Color.White.copy(alpha = .16f), CircleShape)
                    .clickable { chosen = id }.padding(horizontal = 14.dp, vertical = 8.dp),
            )
        }
    }
    val played = { onPlayed() }
    when (source) {
        ALBUMS -> root?.let { FolderMusic(it, d, ctx, module, played) }
        FAVORITES -> FavoriteMusic(d, ctx, played)
        else -> catalogs.firstOrNull { it.id.toString() == source }?.let { c -> key(c.id) { CatalogMusic(c, d, ctx, played) } }
    }
}

private val SHEET_GRID = Modifier.fillMaxWidth().heightIn(max = 560.dp)

/** A box of the grid: its cover (or what it is), its title and what is in it. */
private fun LazyGridScope.box(key: String, title: String, subtitle: String?, art: String?, icon: ImageVector, ctx: HomeContext, count: Int? = null, onClick: () -> Unit) {
    item(key = key, contentType = "box") {
        Column(Modifier.clip(RoundedCornerShape(14.dp)).clickable(onClick = onClick).padding(bottom = 6.dp)) {
            Box(Modifier.fillMaxWidth().aspectRatio(1f).clip(RoundedCornerShape(14.dp)).background(Fz.colors.card), contentAlignment = Alignment.Center) {
                Icon(icon, null, Modifier.size(40.dp), tint = Fz.colors.muted)
                ctx.picture(art)?.let { AsyncImage(it, null, Modifier.matchParentSize(), contentScale = ContentScale.Crop) }
            }
            Text(title, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 6.dp))
            val tracks = count?.let { pluralStringResource(Res.plurals.ambiance_tracks, it, it) }
            val under = listOfNotNull(subtitle?.ifEmpty { null }, tracks).joinToString(" · ")
            if (under.isNotEmpty()) Text(under, fontSize = 12.sp, color = Fz.colors.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}

/** A track: a tap plays it, and those after it. */
private fun LazyGridScope.trackRow(key: String, title: String, subtitle: String?, duration: Int?, onClick: (() -> Unit)?) {
    item(key = key, contentType = "track", span = { GridItemSpan(maxLineSpan) }) {
        Row(
            Modifier.fillMaxWidth().clip(RoundedCornerShape(10.dp)).clickable(enabled = onClick != null) { onClick?.invoke() }.padding(vertical = 10.dp, horizontal = 4.dp),
            verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Icon(FzIcons.Music, null, Modifier.size(16.dp), tint = Fz.colors.muted)
            Column(Modifier.weight(1f)) {
                Text(title, fontSize = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis, color = if (onClick != null) MaterialTheme.colorScheme.onSurface else Fz.colors.muted)
                if (!subtitle.isNullOrEmpty()) Text(subtitle, fontSize = 12.sp, color = Fz.colors.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            if (duration != null) Text(clock(duration), fontSize = 12.sp, color = Fz.colors.muted)
        }
    }
}

private fun LazyGridScope.line(key: String, content: @Composable () -> Unit) {
    item(key = key, contentType = key, span = { GridItemSpan(maxLineSpan) }) { content() }
}

/** Where the user is (a tap goes back up), and « Tout jouer » when there is something to play. */
@Composable
private fun Crumbs(crumbs: List<String>, onUp: (Int) -> Unit, onPlayAll: (() -> Unit)?) {
    Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).horizontalScroll(rememberScrollState()), verticalAlignment = Alignment.CenterVertically) {
            crumbs.forEachIndexed { i, c ->
                if (i > 0) Icon(FzIcons.ChevronRight, null, Modifier.size(14.dp), tint = Fz.colors.muted)
                val last = i == crumbs.lastIndex
                Text(
                    c, fontSize = 13.sp, fontWeight = if (last) FontWeight.SemiBold else FontWeight.Normal, color = if (last) MaterialTheme.colorScheme.onSurface else Fz.colors.muted,
                    modifier = Modifier.clip(RoundedCornerShape(6.dp)).clickable(enabled = !last) { onUp(i) }.padding(4.dp),
                )
            }
        }
        if (onPlayAll != null) TextButton(onClick = onPlayAll) { Text(stringResource(Res.string.ambiance_play_all)) }
    }
}

/** The albums of the folder the module offers: its folders, then its songs, with the folder's cover. */
@Composable
private fun FolderMusic(root: MediaFolder, d: DeviceView, ctx: HomeContext, module: String, onPlayed: () -> Unit) {
    var path by remember { mutableStateOf("") }
    var folder by remember { mutableStateOf<MediaFolder?>(root) }
    var error by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(path) {
        error = null
        if (path.isEmpty()) {
            folder = root
            return@LaunchedEffect
        }
        folder = null
        try {
            folder = ctx.hub.api(ctx.serverId)?.mediaFolder(module, path)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e.message.orEmpty()
        }
    }
    val f = folder
    val crumbs = listOf(stringResource(Res.string.ambiance_albums)) + if (path.isEmpty()) emptyList() else path.split('/')
    val songs = f?.tracks?.filter { it.url != null }.orEmpty().map { it.copy(art = it.art ?: f?.cover) }
    val play = { list: List<MediaTrack> -> ctx.hub.playSongs(ctx.serverId, d, list); onPlayed() }
    Crumbs(crumbs, { i -> path = path.split('/').take(i).joinToString("/") }, songs.takeIf { it.isNotEmpty() }?.let { { play(it) } })
    when {
        error != null -> Muted(error.orEmpty())
        f == null -> Unit
        f.problem != null -> Muted(f.problem)
        f.folders.isEmpty() && f.tracks.isEmpty() -> Muted(stringResource(Res.string.ambiance_folder_empty))
        else -> LazyVerticalGrid(GridCells.Fixed(2), SHEET_GRID, horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            f.folders.forEach { name -> box("folder-$name", name, null, null, FzIcons.Disc3, ctx) { path = if (path.isEmpty()) name else "$path/$name" } }
            f.tracks.forEachIndexed { i, t ->
                val from = songs.indexOfFirst { it.name == t.name }
                trackRow("track-$i-${t.name}", t.title, null, null, if (from >= 0) ({ play(songs.drop(from)) }) else null)
            }
            if (f.truncated) line("truncated") { Muted(stringResource(Res.string.ambiance_folder_truncated)) }
        }
    }
}

/** The favourites of the speakers, with their covers: a tap plays one. */
@Composable
private fun FavoriteMusic(d: DeviceView, ctx: HomeContext, onPlayed: () -> Unit) {
    val s = d.st
    val names = s.words("favorites", true)
    val arts = s.words("favorite_arts")
    val services = s.words("favorite_services")
    if (names.isEmpty()) {
        Muted(stringResource(Res.string.ambiance_no_favorite))
        return
    }
    LazyVerticalGrid(GridCells.Fixed(2), SHEET_GRID, horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        names.forEachIndexed { i, name ->
            val radio = services.getOrNull(i) in setOf("radio", "tunein")
            box("fav-$i-$name", name, null, arts.getOrNull(i), if (radio) FzIcons.Radio else FzIcons.Music, ctx) {
                ctx.deckAct(d, "play_favorite", buildJsonObject { put("favorite", name) })
                onPlayed()
            }
        }
    }
}

/** A song of a catalogue as a deck plays it: its artist and cover with it. */
private fun CatalogItem.song() = MediaTrack(name = title, title = title, url = url, artist = artist, art = art)

/**
 * The music of a service, page by page: its folders, albums and playlists, then its tracks. What the
 * service plays only itself (`uri`) is asked of it, on the speaker leading the deck.
 */
@Composable
private fun CatalogMusic(catalog: DeviceView, d: DeviceView, ctx: HomeContext, onPlayed: () -> Unit) {
    var trail by remember { mutableStateOf(listOf<Place>()) }
    var search by remember { mutableStateOf("") }
    var query by remember { mutableStateOf("") }
    var items by remember { mutableStateOf<List<CatalogItem>?>(null) }
    var more by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val api = ctx.hub.api(ctx.serverId)
    // The search is asked once the typing pauses.
    LaunchedEffect(Unit) { snapshotFlow { search.trim() }.collectLatest { delay(400); query = it } }
    val path = if (query.isNotEmpty()) "" else trail.lastOrNull()?.path.orEmpty()
    LaunchedEffect(path, query) {
        items = null
        more = null
        error = null
        try {
            val page = api?.browse(catalog.id, path, query) ?: return@LaunchedEffect
            items = page.items
            more = page.more
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            error = e.message.orEmpty()
        }
    }
    val nothing = stringResource(Res.string.ambiance_nothing_to_play)
    val leader = d.st.words("zone_speakers", true).firstOrNull().orEmpty()
    fun run(task: suspend () -> Unit) {
        busy = true
        scope.launch {
            try {
                task()
                onPlayed()
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                error = e.message.orEmpty()
            } finally {
                busy = false
            }
        }
    }
    fun playThere(uri: String) = run { ctx.hub.act(ctx.serverId, catalog, "media.catalog", "play", buildJsonObject { put("uri", uri); put("speaker", leader) }) }
    fun playSongs(songs: List<MediaTrack>) = run {
        if (songs.isEmpty()) throw IllegalStateException(nothing)
        ctx.hub.playSongs(ctx.serverId, d, songs)
    }
    /** The tracks of an item, all its pages (an album, a playlist): those with a file. */
    suspend fun tracksOf(item: CatalogItem): List<MediaTrack> {
        if (item.isTrack) return listOfNotNull(item.song().takeIf { item.url != null })
        val out = mutableListOf<MediaTrack>()
        var next: String? = item.path
        var pages = 0
        while (next != null && pages < 10 && api != null) {
            val page = api.browse(catalog.id, next)
            page.items.filter { it.isTrack && it.url != null }.forEach { out += it.song() }
            next = page.more
            pages++
        }
        return out
    }
    OutlinedTextField(
        search, { search = it }, Modifier.fillMaxWidth(), singleLine = true,
        placeholder = { Text(stringResource(Res.string.ambiance_search, catalog.name)) },
        leadingIcon = { Icon(FzIcons.Search, null) },
        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
        shape = RoundedCornerShape(14.dp),
    )
    val list = items.orEmpty()
    val tracks = list.filter { it.isTrack }
    val playable = tracks.filter { it.url != null }
    val here = trail.lastOrNull()
    val playAll: (() -> Unit)? = when {
        busy || query.isNotEmpty() -> null
        playable.isNotEmpty() -> ({ playSongs(playable.map { it.song() }) })
        here?.uri != null -> ({ playThere(here.uri) })
        else -> null
    }
    if (query.isEmpty()) Crumbs(listOf(catalog.name) + trail.map { it.title }, { i -> trail = trail.take(i) }, playAll)
    when {
        error != null -> Muted(error.orEmpty())
        items == null -> Unit
        list.isEmpty() -> Muted(stringResource(if (query.isNotEmpty()) Res.string.ambiance_nothing_found else Res.string.ambiance_nothing_here))
        else -> LazyVerticalGrid(GridCells.Fixed(2), SHEET_GRID, horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            list.filterNot { it.isTrack }.forEachIndexed { i, item ->
                box("box-$i-${item.path ?: item.title}", item.title, item.subtitle, item.art,
                    when (item.kind) { "folder" -> FzIcons.Folder; "playlist" -> FzIcons.ListMusic; else -> FzIcons.Disc3 }, ctx, item.count,
                ) {
                    when {
                        busy -> Unit
                        item.path != null -> { search = ""; query = ""; trail = trail + Place(item.path, item.title, item.uri) }
                        item.uri != null -> playThere(item.uri)
                        else -> run { playSongs(tracksOf(item)) }
                    }
                }
            }
            tracks.forEachIndexed { i, item ->
                val from = playable.indexOf(item)
                trackRow(
                    "track-$i-${item.url ?: item.uri ?: item.title}", item.title, item.subtitle, item.duration,
                    when {
                        busy -> null
                        from >= 0 -> ({ playSongs(playable.drop(from).map { it.song() }) })
                        item.uri != null -> ({ playThere(item.uri) })
                        else -> null
                    },
                )
            }
            more?.let { next ->
                line("more") {
                    TextButton(onClick = {
                        scope.launch {
                            try {
                                val page = api?.browse(catalog.id, next, query) ?: return@launch
                                items = list + page.items
                                more = page.more
                            } catch (e: CancellationException) {
                                throw e
                            } catch (e: Exception) {
                                error = e.message.orEmpty()
                            }
                        }
                    }, Modifier.fillMaxWidth()) { Text(stringResource(Res.string.ambiance_more)) }
                }
            }
        }
    }
}
