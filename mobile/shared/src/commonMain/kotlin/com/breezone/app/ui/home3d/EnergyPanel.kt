package com.breezone.app.ui.home3d

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.resources.*
import com.breezone.app.ui.components.DeviceGroupCard
import com.breezone.app.ui.components.IconBadge
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.screens.formatPower
import com.breezone.app.ui.theme.Fz
import org.jetbrains.compose.resources.stringResource
import kotlin.math.abs
import kotlin.math.roundToInt

private val Flow.icon: ImageVector
    get() = when (this) {
        Flow.Solar -> FzIcons.Sun
        Flow.Grid -> FzIcons.UtilityPole
        Flow.Battery -> FzIcons.BatteryMedium
        Flow.Car -> FzIcons.Car
        Flow.Home -> FzIcons.House
    }

@Composable
private fun HomeEnergy.nameOf(flow: Flow): String {
    val w = power[flow] ?: 0.0
    return when (flow) {
        Flow.Solar -> stringResource(Res.string.energy_solar)
        Flow.Grid -> stringResource(if (w < 0) Res.string.home3d_to_grid else Res.string.home3d_from_grid)
        Flow.Battery -> listOfNotNull(
            soc?.let { stringResource(Res.string.home3d_battery_level, it.roundToInt()) } ?: stringResource(Res.string.energy_battery),
            if (abs(w) < IDLE) null else stringResource(if (w > 0) Res.string.energy_battery_charging else Res.string.home3d_battery_gives),
        ).joinToString(", ")
        Flow.Car -> listOfNotNull(stringResource(Res.string.home3d_car), if (w < IDLE && plugged) stringResource(Res.string.home3d_car_plugged) else null).joinToString(", ")
        Flow.Home -> stringResource(Res.string.energy_home)
    }
}

/** The figures over the land: an icon and a power, that make room for each other. */
@Composable
internal fun EnergyTags(now: HomeEnergy, camera: HomeCamera, at: Map<Flow, Triple<Float, Float, Float>>, onHome: () -> Unit) {
    val shown = Flow.entries.filter { it in now.power && it in at }
    Layout(
        content = {
            shown.forEach { f ->
                Tag(onClick = onHome.takeIf { f == Flow.Home }) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                        Icon(f.icon, now.nameOf(f), Modifier.size(15.dp), tint = f.tint)
                        Text(formatPower(now.power[f]), color = Color.White, fontSize = 12.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
                    }
                }
            }
        },
        modifier = Modifier.fillMaxSize(),
    ) { measurables, constraints ->
        val tags = measurables.map { it.measure(constraints.copy(minWidth = 0, minHeight = 0)) }
        val gap = 4.dp.roundToPx()
        layout(constraints.maxWidth, constraints.maxHeight) {
            val spots = shown.map { camera.project(at.getValue(it)) }
            apart(spots, tags.map { it.width + gap to it.height + gap }).forEachIndexed { i, p ->
                if (p != null) tags[i].place((p.x - tags[i].width / 2f).roundToInt(), (p.y - tags[i].height / 2f).roundToInt())
            }
        }
    }
}

/** The middles of labels, from the top one down, each moved under those it would cover. */
internal fun apart(spots: List<Offset?>, sizes: List<Pair<Int, Int>>): List<Offset?> {
    val placed = arrayOfNulls<Offset>(spots.size)
    val taken = ArrayList<Int>()
    for (i in spots.indices.filter { spots[it] != null }.sortedBy { spots[it]!!.y }) {
        val (x, top) = spots[i]!!
        var y = top
        for (j in taken.sortedBy { placed[it]!!.y }) {
            val p = placed[j]!!
            val (w, h) = (sizes[i].first + sizes[j].first) / 2f to (sizes[i].second + sizes[j].second) / 2f
            if (abs(p.x - x) < w && abs(p.y - y) < h) y = p.y + h
        }
        placed[i] = Offset(x, y)
        taken += i
    }
    return placed.toList()
}

/** The figures of now, and what uses it: that first on a floor, where the rooms are. */
@Composable
internal fun EnergyPanel(now: HomeEnergy, usesFirst: Boolean, roomName: (String) -> String?) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        if (usesFirst) Uses(now, roomName)
        DeviceGroupCard(stringResource(Res.string.energy_now), null) {
            Flow.entries.filter { it in now.power }.forEach { f ->
                Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    IconBadge(f.icon, f.tint, active = true)
                    Text(now.nameOf(f), Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                    Text(formatPower(now.power[f]), fontWeight = FontWeight.SemiBold)
                }
            }
        }
        if (!usesFirst) Uses(now, roomName)
    }
}

@Composable
private fun Uses(now: HomeEnergy, roomName: (String) -> String?) {
    val other = stringResource(Res.string.energy_other)
    DeviceGroupCard(stringResource(Res.string.home3d_uses), null) {
        if (now.uses.isEmpty()) return@DeviceGroupCard Muted(stringResource(Res.string.home3d_no_use))
        val all = now.uses + listOfNotNull(now.other?.let { EnergyUse(other, null, it) })
        val top = all.maxOf { it.power }.coerceAtLeast(1.0)
        all.forEach { use ->
            Column(Modifier.padding(vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    Column(Modifier.weight(1f)) {
                        Text(use.name, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        val room = use.room?.let(roomName)?.takeIf { it != use.name }
                        if (room != null) Text(room, color = Fz.colors.muted, fontSize = 12.sp, lineHeight = 14.sp, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    Text(formatPower(use.power), fontWeight = FontWeight.SemiBold)
                }
                Box(Modifier.fillMaxWidth().height(5.dp).clip(CircleShape).background(Fz.colors.muted.copy(alpha = 0.18f))) {
                    Box(Modifier.fillMaxWidth((use.power / top).toFloat()).height(5.dp).clip(CircleShape).background(Fz.colors.heat))
                }
            }
        }
    }
}
