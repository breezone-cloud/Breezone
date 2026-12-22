package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.breezone.app.data.ClimateHeaterMode
import com.breezone.app.data.ComfortColumns
import com.breezone.app.data.ComfortPlan
import com.breezone.app.data.ComfortProfile
import com.breezone.app.data.ComfortProfileRef
import com.breezone.app.data.ComfortProfileWrite
import com.breezone.app.data.ComfortRoom
import com.breezone.app.data.Hub
import com.breezone.app.data.Room
import com.breezone.app.data.ServerDevices
import com.breezone.app.data.comfortColumns
import com.breezone.app.data.comfortDevices
import com.breezone.app.resources.*
import com.breezone.app.ui.formatTemp
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull
import org.jetbrains.compose.resources.getString
import org.jetbrains.compose.resources.stringArrayResource
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

private val COLORS = listOf("#f97316", "#a78bfa", "#38bdf8", "#22c55e", "#f59e0b", "#ef4444")
private const val MAX_PROFILES = 20
private val OFF = JsonPrimitive("off")

/** A profile being written, with the id it was saved under (`null`: new). */
private data class ComfortDraft(val id: Long?, val key: String, val write: ComfortProfileWrite)

private fun draftsOf(list: List<ComfortProfile>) = list.map { ComfortDraft(it.id, "p${it.id}", it.write) }

private fun profile(name: String, color: String, c: ComfortColumns, heat: JsonPrimitive, cool: JsonPrimitive, heater: String) =
    ComfortProfileWrite(name, color, heat = heat.takeIf { c.zones }, cool = cool.takeIf { c.cools }, heater = heater.takeIf { c.heaters })

/** The profiles proposed to a home that has none. */
private suspend fun suggested(c: ComfortColumns) = listOf(
    profile(getString(Res.string.comfort_name_comfort), COLORS[0], c, JsonPrimitive(20), JsonPrimitive(25), "comfort"),
    profile(getString(Res.string.comfort_name_eco), COLORS[1], c, JsonPrimitive(17), JsonPrimitive(27), "eco"),
    profile(getString(Res.string.comfort_name_away), COLORS[2], c, JsonPrimitive(12), OFF, "frost"),
).mapIndexed { i, w -> ComfortDraft(null, "s$i", w) }

/** Confort thermique › Profiles: what the climate is set to, and what the automations plan. */
@Composable
fun ComfortProfilesScreen(serverId: String, onBack: () -> Unit) {
    val hub = koinInject<Hub>()
    val scope = rememberCoroutineScope()
    val admin = hub.api(serverId)?.user?.isAdmin == true
    val servers by hub.servers.collectAsState()
    val all by hub.devices.collectAsState()
    LaunchedEffect(serverId) { hub.refreshDevices(serverId) }
    val server = all[serverId] ?: ServerDevices()
    val installations = servers.firstOrNull { it.account.id == serverId }?.installations.orEmpty()
    val mine = remember(server.devices, installations) { comfortDevices(server.devices, installations) }
    val columns = remember(mine, installations) { comfortColumns(mine, installations) }
    val rooms = server.rooms.filter { r -> mine.any { it.roomId == r.id } }.sortedBy { it.position }

    var list by remember { mutableStateOf<List<ComfortProfile>?>(null) }
    var plan by remember { mutableStateOf(ComfortPlan()) }
    var drafts by remember { mutableStateOf<List<ComfortDraft>>(emptyList()) }
    var saving by remember { mutableStateOf(false) }
    val reload: suspend () -> Unit = {
        hub.attempt(serverId) { comfortProfiles() }?.let {
            list = it
            drafts = if (it.isEmpty() && admin) suggested(columns) else draftsOf(it)
        }
        hub.attempt(serverId) { comfortPlan() }?.let { plan = it }
    }
    LaunchedEffect(serverId, server.loaded) { if (server.loaded) reload() }
    val saved = draftsOf(list.orEmpty())
    val issue = drafts.firstOrNull { it.write.name.isBlank() || !it.write.setsSomething }
    val refs = list.orEmpty().map { it.ref }

    fun save() {
        saving = true
        scope.launch {
            saved.filter { s -> drafts.none { it.id == s.id } }.forEach { s -> hub.attempt(serverId) { deleteComfortProfile(s.id!!) } }
            drafts.forEach { d ->
                val w = d.write.copy(name = d.write.name.trim())
                when {
                    d.id == null -> hub.attempt(serverId) { createComfortProfile(w) }
                    saved.firstOrNull { it.id == d.id }?.write != d.write -> hub.attempt(serverId) { saveComfortProfile(d.id, w) }
                }
            }
            reload()
            saving = false
        }
    }

    Scaffold(topBar = { FzTopBar(stringResource(Res.string.comfort_title), stringResource(Res.string.house_climate), onBack) }) { padding ->
        LazyColumn(
            Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = padding.calculateTopPadding() + 4.dp, bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (list == null) return@LazyColumn
            if (mine.isEmpty()) {
                item(key = "none", contentType = "note") { SectionCard { Muted(stringResource(Res.string.comfort_no_device)) } }
                return@LazyColumn
            }
            item(key = "profiles", contentType = "profiles") {
                SectionCard {
                    SectionTitle(stringResource(Res.string.charge_profiles_list))
                    Caption(stringResource(Res.string.comfort_hint))
                    if (drafts.isEmpty()) Muted(stringResource(Res.string.comfort_empty))
                    if (admin && list.orEmpty().isEmpty() && drafts.isNotEmpty()) Caption(stringResource(Res.string.comfort_start))
                    drafts.forEachIndexed { i, d ->
                        ProfileEditor(
                            d.write,
                            view = list.orEmpty().firstOrNull { it.id == d.id },
                            columns = columns,
                            rooms = rooms,
                            admin = admin,
                            onChange = { w -> drafts = drafts.mapIndexed { j, o -> if (j == i) o.copy(write = w) else o } },
                            onRemove = { drafts = drafts.filterIndexed { j, _ -> j != i } },
                        )
                    }
                    if (issue != null) {
                        Caption(
                            if (issue.write.name.isBlank()) stringResource(Res.string.charge_profiles_needs_name)
                            else stringResource(Res.string.comfort_sets_nothing, issue.write.name),
                            color = MaterialTheme.colorScheme.error,
                        )
                    }
                    if (admin) {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedButton(
                                onClick = {
                                    scope.launch {
                                        val n = drafts.size
                                        val first = suggested(columns).first().write
                                        val w = first.copy(name = getString(Res.string.charge_profiles_n, n + 1), color = COLORS[n % COLORS.size])
                                        drafts = drafts + ComfortDraft(null, "n$n-${saved.size}", w)
                                    }
                                },
                                enabled = drafts.size < MAX_PROFILES,
                                shape = Fz.shapes.button,
                            ) { Text(stringResource(Res.string.charge_profiles_add)) }
                            Button(
                                onClick = ::save,
                                enabled = !saving && issue == null && drafts.map { it.id to it.write } != saved.map { it.id to it.write },
                                shape = Fz.shapes.button,
                            ) { Text(stringResource(Res.string.common_save)) }
                        }
                    }
                    if (columns.zones) Caption(stringResource(Res.string.comfort_mode_hint))
                    Caption(stringResource(Res.string.comfort_off_hint))
                }
            }
            item(key = "plan", contentType = "plan") { WeekCard(plan, refs) }
        }
    }
}

/** What the automations plan for the whole home over a week (read only). */
@Composable
private fun WeekCard(plan: ComfortPlan, profiles: List<ComfortProfileRef>) {
    val names = stringArrayResource(Res.array.days_names)
    SectionCard {
        SectionTitle(stringResource(Res.string.charging_plan_title))
        Caption(stringResource(Res.string.comfort_plan_hint))
        if (plan.automations.isEmpty() && plan.week.isEmpty()) {
            Muted(stringResource(Res.string.comfort_plan_empty))
            return@SectionCard
        }
        plan.week.forEach { w ->
            Text(
                if (w.days.size == 7) stringResource(Res.string.charge_profiles_every_day) else daysRange(w.days, names),
                style = MaterialTheme.typography.bodySmall,
            )
            UsualDayBar(w.segments.map { comfortPart(it.start, it.end, it.effect, profiles) })
        }
        if (plan.week.isNotEmpty()) {
            HourAxis()
            ComfortLegend(profiles)
        }
        plan.automations.forEach { r ->
            Column(Modifier.alpha(if (r.enabled) 1f else 0.6f)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(r.name, Modifier.weight(1f), fontWeight = FontWeight.Medium)
                    Caption(stringResource(if (r.enabled) Res.string.charge_profiles_active else Res.string.charge_profiles_disabled))
                }
                Caption(ruleSentence(r.summary))
                if (!r.placed) Caption(stringResource(Res.string.comfort_not_placed))
            }
        }
        Caption(stringResource(Res.string.comfort_assumed))
    }
}

/** "Lun – Ven" for days that follow each other, their list otherwise (1 Monday … 7 Sunday). */
internal fun daysRange(days: List<Int>, names: List<String>): String {
    val d = days.sorted()
    val follow = d.size > 2 && d.last() - d.first() == d.size - 1
    return if (follow) "${names[d.first() - 1]} – ${names[d.last() - 1]}" else d.joinToString(", ") { names[it - 1] }
}

@Composable
private fun ProfileEditor(
    w: ComfortProfileWrite,
    view: ComfortProfile?,
    columns: ComfortColumns,
    rooms: List<Room>,
    admin: Boolean,
    onChange: (ComfortProfileWrite) -> Unit,
    onRemove: () -> Unit,
) {
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(MaterialTheme.colorScheme.surfaceVariant.copy(alpha = 0.5f)).padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(
                value = w.name,
                onValueChange = { onChange(w.copy(name = it.take(60))) },
                enabled = admin,
                singleLine = true,
                label = { Text(stringResource(Res.string.charge_profiles_name)) },
                modifier = Modifier.weight(1f),
            )
            if (admin) IconTextButton(FzIcons.Trash2, stringResource(Res.string.common_delete), onRemove, MaterialTheme.colorScheme.error)
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            COLORS.filter { admin || it == w.color }.forEach { c ->
                Box(
                    Modifier.size(22.dp).clip(CircleShape).background(profileColor(c))
                        .then(if (w.color == c) Modifier.border(2.dp, MaterialTheme.colorScheme.onSurface, CircleShape) else Modifier)
                        .then(if (admin) Modifier.clickable { onChange(w.copy(color = c)) } else Modifier),
                )
            }
        }
        val keep = stringResource(Res.string.comfort_keep)
        if (columns.zones) {
            Caption(stringResource(Res.string.comfort_mode))
            val modes = listOfNotNull(
                null to keep,
                "heat" to stringResource(Res.string.comfort_mode_heat),
                if (columns.cools || w.mode == "cool") "cool" to stringResource(Res.string.comfort_mode_cool) else null,
            )
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                modes.forEach { (mode, label) ->
                    FilterChip(selected = w.mode == mode, enabled = admin, onClick = { onChange(w.copy(mode = mode)) }, label = { Text(label) })
                }
            }
        }
        Levels(w.heat, w.cool, w.heater, columns, keep, admin) { heat, cool, heater -> onChange(w.copy(heat = heat, cool = cool, heater = heater)) }
        w.rooms.forEachIndexed { i, r ->
            RoomException(
                r,
                name = rooms.firstOrNull { it.id == r.roomId }?.name ?: stringResource(Res.string.comfort_room_deleted),
                columns = columns,
                admin = admin,
                onChange = { n -> onChange(w.copy(rooms = w.rooms.mapIndexed { j, o -> if (j == i) n else o })) },
                onRemove = { onChange(w.copy(rooms = w.rooms.filterIndexed { j, _ -> j != i })) },
            )
        }
        val left = rooms.filter { r -> w.rooms.none { it.roomId == r.id } }
        if (admin && left.isNotEmpty() && rooms.size > 1) {
            MenuChip(stringResource(Res.string.comfort_add_room), true, left.map { it.id to it.name }, plus = true) { id ->
                onChange(w.copy(rooms = w.rooms + ComfortRoom(id)))
            }
        }
        val uses = view?.let { it.automations + it.scenes }.orEmpty()
        Caption(if (uses.isEmpty()) stringResource(Res.string.comfort_unused) else stringResource(Res.string.comfort_used_by, uses.joinToString(" · ") { it.name }))
    }
}

@Composable
private fun RoomException(r: ComfortRoom, name: String, columns: ComfortColumns, admin: Boolean, onChange: (ComfortRoom) -> Unit, onRemove: () -> Unit) {
    Column(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).border(1.dp, MaterialTheme.colorScheme.outlineVariant, RoundedCornerShape(12.dp)).padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(name, Modifier.weight(1f), fontWeight = FontWeight.Medium)
            if (admin) IconButton(onClick = onRemove) { Icon(FzIcons.X, stringResource(Res.string.common_delete), Modifier.size(18.dp)) }
        }
        FilterChip(
            selected = r.leave,
            enabled = admin,
            onClick = { onChange(ComfortRoom(r.roomId, leave = !r.leave)) },
            label = { Text(stringResource(Res.string.comfort_leave)) },
        )
        if (!r.leave) {
            Levels(r.heat, r.cool, r.heater, columns, stringResource(Res.string.comfort_as_profile), admin) { heat, cool, heater ->
                onChange(r.copy(heat = heat, cool = cool, heater = heater))
            }
        }
    }
}

/** Heating, cooling and pilot-wire heaters, those the home has; [none]: how nothing is said. */
@Composable
private fun Levels(
    heat: JsonPrimitive?,
    cool: JsonPrimitive?,
    heater: String?,
    columns: ComfortColumns,
    none: String,
    enabled: Boolean,
    onChange: (JsonPrimitive?, JsonPrimitive?, String?) -> Unit,
) {
    if (columns.zones) LevelRow(stringResource(Res.string.comfort_heating), heat, 20.0, none, enabled) { onChange(it, cool, heater) }
    if (columns.cools) LevelRow(stringResource(Res.string.comfort_cooling), cool, 25.0, none, enabled) { onChange(heat, it, heater) }
    if (columns.heaters) {
        val modes = ClimateHeaterMode.entries.filter { it != ClimateHeaterMode.Schedule }.map { it.wire to stringResource(it.text) }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Caption(stringResource(Res.string.comfort_heaters), Modifier.weight(1f))
            MenuChip(modes.firstOrNull { it.first == heater }?.second ?: none, enabled, listOf<Pair<String?, String>>(null to none) + modes) { onChange(heat, cool, it) }
        }
    }
}

/** A temperature with its two buttons, off, or nothing. */
@Composable
private fun LevelRow(label: String, value: JsonPrimitive?, usual: Double, none: String, enabled: Boolean, onChange: (JsonPrimitive?) -> Unit) {
    val degrees = value?.doubleOrNull
    Column {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Caption(label, Modifier.weight(1f))
            if (degrees != null) {
                val step = { by: Double -> onChange(JsonPrimitive((degrees + by).coerceIn(10.0, 30.0))) }
                IconButton(onClick = { step(-0.5) }, enabled = enabled) { Icon(FzIcons.Minus, stringResource(Res.string.common_lower), Modifier.size(18.dp)) }
                IconButton(onClick = { step(0.5) }, enabled = enabled) { Icon(FzIcons.Plus, stringResource(Res.string.common_raise), Modifier.size(18.dp)) }
            }
        }
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(degrees != null, { if (degrees == null) onChange(JsonPrimitive(usual)) }, { Text(formatTemp(degrees ?: usual)) }, enabled = enabled)
            FilterChip(value == OFF, { onChange(OFF) }, { Text(stringResource(Res.string.comfort_switch_off)) }, enabled = enabled)
            FilterChip(value == null, { onChange(null) }, { Text(none) }, enabled = enabled)
        }
    }
}

@Composable
private fun <K> MenuChip(label: String, enabled: Boolean, options: List<Pair<K, String>>, plus: Boolean = false, onPick: (K) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        AssistChip(
            onClick = { open = true },
            enabled = enabled,
            label = { Text(label) },
            leadingIcon = if (plus) ({ Icon(FzIcons.Plus, null, Modifier.size(16.dp)) }) else null,
            trailingIcon = if (plus) null else ({ Icon(FzIcons.ChevronDown, null, Modifier.size(16.dp)) }),
        )
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            options.forEach { (key, text) ->
                DropdownMenuItem(
                    text = { Text(text) },
                    onClick = {
                        open = false
                        onPick(key)
                    },
                )
            }
        }
    }
}
