package com.breezone.app.ui.screens

import com.breezone.app.ui.tickingSeconds
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.DeviceView
import com.breezone.app.data.Hub
import com.breezone.app.data.Room
import com.breezone.app.data.SensorContactState
import com.breezone.app.data.ShedDevice
import com.breezone.app.data.SheddingView
import com.breezone.app.resources.*
import com.breezone.app.ui.clock
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.nowSeconds
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource
import kotlin.math.roundToInt

/** Load shedding and the open windows of the server, read every 10 s; `refresh` reads it again now. */
@Composable
internal fun rememberShedding(hub: Hub, serverId: String, refresh: Int = 0): SheddingView? {
    var view by remember(serverId) { mutableStateOf<SheddingView?>(null) }
    LaunchedEffect(serverId, refresh) {
        while (true) {
            runCatching { hub.api(serverId)?.shedding() }.getOrNull()?.let { view = it }
            delay(10_000)
        }
    }
    return view
}

/** « Délesté · Éco » (amber) or « Fenêtre ouverte · Hors-gel » (frost blue). */
@Composable
internal fun HoldFlag(window: Boolean, mode: String?, minutes: Long? = null) {
    val color = if (window) Fz.colors.cool else Fz.colors.warning
    val label = when {
        !window -> stringResource(Res.string.shedding_flag_shed)
        minutes != null -> stringResource(Res.string.shedding_flag_window_since, minutes.coerceAtLeast(1))
        else -> stringResource(Res.string.shedding_flag_window)
    }
    Row(
        Modifier.clip(RoundedCornerShape(50)).background(color.copy(alpha = 0.15f)).padding(horizontal = 8.dp, vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(if (window) FzIcons.AppWindow else FzIcons.ZapOff, null, Modifier.size(12.dp), tint = color)
        Spacer(Modifier.width(4.dp))
        Text(if (mode != null) stringResource(Res.string.shedding_flag_mode, label, mode) else label, color = color, fontSize = 11.sp, fontWeight = FontWeight.Medium)
    }
}

private fun kw(w: Double) = "${((w / 100).roundToInt() / 10.0).toString().replace('.', ',')} kW"

/** The band of the heaters while some are shed: it opens the Énergie screen. */
@Composable
internal fun SheddingBanner(view: SheddingView?, heaters: List<DeviceView>, onOpen: () -> Unit) {
    if (view == null || !view.enabled) return
    val shed = view.holds.filter { h -> h.reason == "shed" && heaters.any { it.id == h.deviceId } }
    if (shed.isEmpty()) return
    val names = view.devices.filter { d -> shed.any { it.deviceId == d.deviceId } }.joinToString(", ") { it.name }
    val amber = Fz.colors.warning
    SectionCard(Modifier.clickable(onClick = onOpen)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(FzIcons.ZapOff, null, Modifier.size(20.dp), tint = amber)
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Text(stringResource(Res.string.shedding_banner_title), fontWeight = FontWeight.SemiBold)
                Caption(stringResource(Res.string.shedding_banner_text, names, clock(shed.minOf { it.since })))
            }
            Icon(FzIcons.ChevronRight, null, Modifier.size(16.dp), tint = Fz.colors.muted)
        }
    }
}

/** A line of the list: the heaters of a room together, a relay on its own. */
private data class ShedLine(val key: String, val name: String, val relay: Boolean, val devices: List<ShedDevice>) {
    val action get() = devices.first().action ?: if (relay) "off" else "eco"
    val state get() = listOf("shed", "window", "ready", "idle", "offline").firstOrNull { s -> devices.any { it.state == s } } ?: "idle"
    val power get() = devices.mapNotNull { it.power }.takeIf { it.isNotEmpty() }?.sum()
}

private fun lines(devices: List<ShedDevice>, rooms: List<Room>): List<ShedLine> {
    val out = mutableListOf<ShedLine>()
    for (d in devices) {
        val room = rooms.firstOrNull { d.kind == "heater" && it.id == d.roomId }
        val key = room?.let { "r${it.id}" } ?: "d${d.deviceId}"
        val i = out.indexOfFirst { it.key == key }
        if (i >= 0) out[i] = out[i].copy(devices = out[i].devices + d)
        else out += ShedLine(key, room?.name ?: d.name, d.kind == "relay", listOf(d))
    }
    return out
}

@Composable
private fun actionText(a: String) = stringResource(
    when (a) {
        "frost" -> Res.string.heater_mode_frost
        "off" -> Res.string.heater_mode_off
        else -> Res.string.heater_mode_eco
    },
)

/** The block « Délestage » of the Énergie screen, while load shedding is switched on: read only. */
@Composable
internal fun SheddingCard(view: SheddingView, rooms: List<Room>) {
    val kva = view.powerKva ?: return
    val max = kva * 1000
    val limit = max * view.threshold / 100
    val grid = (view.grid ?: 0.0).coerceAtLeast(0.0)
    SectionCard {
        SectionTitle(stringResource(Res.string.shedding_title), FzIcons.ZapOff)
        if (!view.meter) {
            Muted(stringResource(Res.string.shedding_no_meter))
        } else {
            Caption(stringResource(Res.string.shedding_now))
            Text(view.grid?.let { kw(grid) } ?: "–", style = MaterialTheme.typography.headlineMedium, color = if (grid > limit) Fz.colors.warning else MaterialTheme.colorScheme.onSurface)
            Box(Modifier.fillMaxWidth().height(10.dp).clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.surfaceVariant)) {
                Box(Modifier.fillMaxWidth((grid / max).toFloat().coerceIn(0f, 1f)).fillMaxHeight().clip(RoundedCornerShape(50)).background(if (grid > limit) Fz.colors.warning else Fz.colors.success))
            }
            Caption(stringResource(Res.string.shedding_threshold, kva.toString().removeSuffix(".0").replace('.', ','), view.threshold, kw(limit)))
        }
        Spacer(Modifier.height(4.dp))
        Text(stringResource(Res.string.shedding_order), fontWeight = FontWeight.SemiBold)
        Caption(stringResource(Res.string.shedding_order_hint))
        lines(view.devices, rooms).forEachIndexed { i, l ->
            Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("${i + 1}", fontWeight = FontWeight.SemiBold, modifier = Modifier.width(22.dp))
                Column(Modifier.weight(1f)) {
                    Text(l.name, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Caption(
                        (
                            listOf(if (l.relay) stringResource(Res.string.shedding_relay) else pluralStringResource(Res.plurals.heater_room_count, l.devices.size, l.devices.size)) +
                                listOfNotNull(l.power?.let(::formatPower)) + actionText(l.action)
                            ).joinToString(" · "),
                    )
                }
                when (l.state) {
                    "shed" -> HoldFlag(window = false, mode = null)
                    "window" -> HoldFlag(window = true, mode = null)
                    else -> Caption(stringResource(if (l.state == "ready") Res.string.shedding_state_ready else if (l.state == "offline") Res.string.climate_device_unavailable else Res.string.shedding_state_idle))
                }
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(stringResource(Res.string.shedding_today), fontWeight = FontWeight.SemiBold)
        val today = view.journal.take(8)
        if (today.isEmpty()) Caption(stringResource(Res.string.shedding_none_today))
        today.forEach { e ->
            val room = rooms.firstOrNull { it.id == e.roomId }?.name ?: e.name
            val mode = e.mode?.let { actionOrMode(it) }
            val text = when (e.kind) {
                "shed" -> stringResource(Res.string.shedding_event_shed, e.name, mode ?: "")
                "restored" -> stringResource(Res.string.shedding_event_restored, e.name, mode ?: "")
                "window_open" -> stringResource(Res.string.shedding_event_window_open, room)
                else -> stringResource(Res.string.shedding_event_window_closed, room)
            }
            Row(Modifier.fillMaxWidth()) {
                Caption(clock(e.at), Modifier.width(48.dp))
                Text(text, fontSize = 13.sp)
            }
        }
        Caption(stringResource(Res.string.shedding_charger_note))
    }
}

@Composable
private fun actionOrMode(wire: String): String? = heaterModeOf(wire)?.let { stringResource(it.text) }

/** The section « Fenêtre ouverte » of the screen of a room with a contact sensor. */
@Composable
internal fun RoomWindowCard(hub: Hub, serverId: String, roomId: Long?, view: SheddingView?, contacts: List<DeviceView>, canDrive: Boolean, onChanged: () -> Unit) {
    val rule = view?.windows?.firstOrNull { it.roomId == roomId } ?: return
    val scope = rememberCoroutineScope()
    var busy by remember { mutableStateOf(false) }
    val set: (Boolean, Int) -> Unit = { enabled, delay ->
        busy = true
        scope.launch {
            runCatching { hub.api(serverId)?.setRoomWindow(rule.roomId, enabled, delay) }
            busy = false
            onChanged()
        }
    }
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                SectionTitle(stringResource(Res.string.window_title))
                Caption(stringResource(Res.string.window_text))
            }
            Switch(rule.enabled, { set(it, rule.delayMinutes) }, enabled = canDrive && !busy)
        }
        contacts.forEach { d ->
            val open = d.stateAs(SensorContactState.serializer())?.open == true
            Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(FzIcons.AppWindow, null, Modifier.size(16.dp), tint = Fz.colors.muted)
                Spacer(Modifier.width(8.dp))
                Text(d.name, modifier = Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(
                    stringResource(if (!d.available) Res.string.climate_device_unavailable else if (open) Res.string.window_open else Res.string.window_closed),
                    color = if (open) Fz.colors.cool else Fz.colors.muted,
                    fontSize = 13.sp,
                )
            }
        }
        if (rule.enabled) {
            Caption(stringResource(Res.string.window_after))
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf(0, 1, 2, 5).forEach { m ->
                    FilterChip(
                        selected = rule.delayMinutes == m,
                        enabled = canDrive && !busy,
                        onClick = { if (rule.delayMinutes != m) set(true, m) },
                        label = { Text(if (m == 0) stringResource(Res.string.window_now) else stringResource(Res.string.window_minutes, m)) },
                        shape = Fz.shapes.button,
                    )
                }
            }
        }
    }
}

/** Minutes since a moment (seconds). */
@Composable
internal fun minutesSince(ts: Long): Long = (tickingSeconds() - ts) / 60
