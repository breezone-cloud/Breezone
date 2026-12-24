package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.breezone.app.data.ComfortCommand
import com.breezone.app.data.ComfortEffect
import com.breezone.app.data.ComfortEffectMode
import com.breezone.app.data.ComfortProfile
import com.breezone.app.data.ComfortProfileRef
import com.breezone.app.data.DeviceComfort
import com.breezone.app.data.Hub
import com.breezone.app.data.Mode
import com.breezone.app.resources.*
import com.breezone.app.ui.formatTemp
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.labelRes
import com.breezone.app.ui.nowSeconds
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.getPluralString
import org.jetbrains.compose.resources.getString
import org.jetbrains.compose.resources.stringResource

/** The mode of a zone as the server writes it. */
private fun zoneMode(wire: String?): Mode? = when (wire) {
    "stop" -> Mode.Stop
    "cooling" -> Mode.Cooling
    "heating" -> Mode.Heating
    "fan" -> Mode.Fan
    "dry" -> Mode.Dry
    "aux_heating" -> Mode.AuxHeating
    "auto" -> Mode.Auto
    else -> null
}

@Composable
internal fun comfortText(e: ComfortEffect?, profiles: List<ComfortProfileRef>): String = when {
    e == null -> ""
    e.mode == ComfortEffectMode.Comfort -> profiles.firstOrNull { it.id == e.profileId }?.name ?: stringResource(Res.string.comfort_deleted)
    e.on == false -> stringResource(Res.string.comfort_off)
    else -> {
        val mode = e.to?.let { heaterModeOf(it)?.text ?: zoneMode(it)?.labelRes }?.let { stringResource(it) }
        listOfNotNull(mode, e.setpoint?.let { formatTemp(it) }).joinToString(" · ").ifEmpty { stringResource(Res.string.comfort_on) }
    }
}

@Composable
internal fun profileColor(color: String?): Color = hexColor(color) ?: MaterialTheme.colorScheme.primary

@Composable
private fun comfortColor(e: ComfortEffect?, profiles: List<ComfortProfileRef>): Color = when {
    e == null -> Color.Transparent
    e.mode == ComfortEffectMode.Comfort -> profileColor(profiles.firstOrNull { it.id == e.profileId }?.color)
    e.isOff -> MaterialTheme.colorScheme.surfaceVariant
    else -> when (e.to) {
        "cooling", "frost" -> Fz.colors.cool
        "heating", "aux_heating", "comfort", "comfort_1", "comfort_2" -> Fz.colors.heat
        "eco", "fan" -> Fz.colors.fan
        else -> MaterialTheme.colorScheme.primary
    }
}

@Composable
internal fun comfortPart(start: Long, end: Long, e: ComfortEffect?, profiles: List<ComfortProfileRef>) =
    PlanPart(start, end, comfortColor(e, profiles), comfortText(e, profiles), quiet = e == null || e.isOff)

@Composable
internal fun ComfortLegend(profiles: List<ComfortProfileRef>) = PlanLegend(profiles.map { it.name to profileColor(it.color) })

/** What the automations plan for a zone or a heater (read only); nothing with an older server. */
@Composable
internal fun ComfortPlanCard(hub: Hub, serverId: String, deviceId: Long, heater: Boolean, onProfiles: (() -> Unit)?) {
    var view by remember(serverId, deviceId) { mutableStateOf<DeviceComfort?>(null) }
    LaunchedEffect(serverId, deviceId) {
        while (true) {
            runCatching { hub.api(serverId)?.deviceComfort(deviceId) }.getOrNull()?.let { view = it }
            delay(60_000)
        }
    }
    val v = view ?: return
    val current = v.at(nowSeconds())
    val rule = current?.let { c -> v.automations.firstOrNull { it.id == c.automationId } }
    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) { SectionTitle(stringResource(Res.string.charging_plan_title)) }
            onProfiles?.let { TextButton(onClick = it) { Text(stringResource(Res.string.charge_profiles_manage)) } }
        }
        val what = comfortText(current?.effect, v.profiles)
        Caption(
            when {
                current != null && rule != null -> stringResource(Res.string.comfort_now_by, what, rule.name)
                current != null -> stringResource(Res.string.comfort_now, what)
                v.automations.isNotEmpty() -> stringResource(Res.string.comfort_now_nothing)
                heater -> stringResource(Res.string.comfort_none_heater)
                else -> stringResource(Res.string.comfort_none_zone)
            },
        )
        if (v.ownSchedule) PlanNote(stringResource(Res.string.comfort_own_schedule), stringResource(Res.string.comfort_own_schedule_hint))
        if (v.days.isNotEmpty()) {
            Column(Modifier.alpha(if (v.ownSchedule) 0.4f else 1f), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                PlanDays(v.days.map { d -> PlanDay(d.day, d.color, d.segments.map { comfortPart(it.start, it.end, it.effect, v.profiles) }) })
                ComfortLegend(v.profiles)
                Caption(stringResource(Res.string.comfort_by_hand))
            }
        }
    }
}

@Composable
internal fun ProfileDot(color: String?) = Box(Modifier.size(10.dp).background(profileColor(color), CircleShape))

/** Confort thermique: a profile for the whole home in one tap, or the one planned at this hour. */
@Composable
internal fun ComfortChips(hub: Hub, serverId: String, canControl: Boolean, onProfiles: (() -> Unit)?) {
    val scope = rememberCoroutineScope()
    var profiles by remember(serverId) { mutableStateOf<List<ComfortProfile>?>(null) }
    var busy by remember { mutableStateOf(false) }
    LaunchedEffect(serverId) { profiles = runCatching { hub.api(serverId)?.comfortProfiles() }.getOrNull() }
    val list = profiles ?: return
    if (list.isEmpty() && onProfiles == null) return

    fun apply(profileId: Long?) {
        busy = true
        scope.launch {
            hub.attempt(serverId) { applyComfort(ComfortCommand(profileId)) }?.let { r ->
                val failed = r.results.count { !it.ok }
                hub.notify(
                    when {
                        failed > 0 -> getPluralString(Res.plurals.comfort_failed, failed, failed)
                        r.results.isEmpty() -> getString(Res.string.comfort_nothing)
                        else -> getString(Res.string.comfort_applied)
                    },
                )
                hub.refreshDevices(serverId)
            }
            busy = false
        }
    }

    Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (canControl) {
            list.forEach { p ->
                AssistChip(onClick = { apply(p.id) }, enabled = !busy, label = { Text(p.name) }, leadingIcon = { ProfileDot(p.color) }, shape = Fz.shapes.button)
            }
            if (list.isNotEmpty()) {
                AssistChip(
                    onClick = { apply(null) },
                    enabled = !busy,
                    label = { Text(stringResource(Res.string.comfort_planned)) },
                    leadingIcon = { Icon(FzIcons.CalendarClock, null, Modifier.size(16.dp)) },
                    shape = Fz.shapes.button,
                )
            }
        }
        onProfiles?.let { open ->
            AssistChip(
                onClick = open,
                label = { Text(stringResource(if (list.isEmpty()) Res.string.comfort_title else Res.string.charge_profiles_manage)) },
                leadingIcon = { Icon(FzIcons.Settings, null, Modifier.size(16.dp)) },
                shape = Fz.shapes.button,
            )
        }
    }
}
