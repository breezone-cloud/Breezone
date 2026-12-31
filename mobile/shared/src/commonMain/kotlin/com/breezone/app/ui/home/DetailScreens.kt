package com.breezone.app.ui.home

import kotlinx.coroutines.flow.lastOrNull
import com.breezone.app.data.Reads
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.CatalogTrait
import com.breezone.app.data.DeviceHistory
import com.breezone.app.data.DeviceView
import com.breezone.app.data.Hub
import com.breezone.app.data.Measure
import com.breezone.app.data.Periods
import com.breezone.app.data.RoomChart
import com.breezone.app.data.RoomLine
import com.breezone.app.data.TEMPERATURE_KEY
import com.breezone.app.data.TraitIds
import com.breezone.app.data.deviceCharts
import com.breezone.app.data.installation
import com.breezone.app.data.isNumber
import com.breezone.app.data.measures
import com.breezone.app.data.resolvedBy
import com.breezone.app.data.roomCharts
import com.breezone.app.data.shownOnCards
import com.breezone.app.data.traitOf
import com.breezone.app.resources.*
import com.breezone.app.ui.clock
import com.breezone.app.ui.components.CommandIndicator
import com.breezone.app.ui.components.DeviceGroupCard
import com.breezone.app.ui.components.MeasureChart
import com.breezone.app.ui.components.MeasureCurve
import com.breezone.app.ui.components.Notice
import com.breezone.app.ui.components.NoticeCard
import com.breezone.app.ui.components.PeriodChips
import com.breezone.app.ui.components.measureText
import com.breezone.app.ui.day
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.nowSeconds
import com.breezone.app.ui.relativeTime
import com.breezone.app.ui.screens.Caption
import com.breezone.app.ui.screens.FzPullRefresh
import com.breezone.app.ui.screens.FzTopBar
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.screens.SectionCard
import com.breezone.app.ui.screens.brandOf
import com.breezone.app.ui.screens.formatEnergy
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

/** What the detail of a device or of a room needs of its home: only the devices that go with it. */
@Composable
internal fun rememberDetailContext(serverId: String, installationId: Long?, nav: HomeNav): HomeContext {
    val hub = koinInject<Hub>()
    val servers by hub.servers.collectAsState()
    val deviceStatus by hub.deviceStatus.collectAsState()
    val commandStatus by hub.commandStatus.collectAsState()
    LaunchedEffect(serverId) { hub.followDevices(serverId, everyMs = 5_000) }
    val inst = installationId?.let { servers.installation(serverId, it) }
    val data = installationDevices(serverId, installationId)
    return remember(hub, serverId, installationId, inst, data, deviceStatus, commandStatus, nav) {
        HomeContext(
            hub = hub, serverId = serverId, installation = inst,
            devices = data.devices.filter { d -> d.sourceId != null || d.installationId == installationId },
            rooms = data.rooms, server = data, pages = AppPage.of(PageContext(inst, data)), live = null, day = null, weather = null,
            routines = null, deviceStatus = deviceStatus, commandStatus = commandStatus, nav = nav,
        )
    }
}

/** The catalog, null while it is read. */
@Composable
internal fun rememberCatalog(hub: Hub, serverId: String, traits: List<String>): List<CatalogTrait>? {
    val catalog by produceState<List<CatalogTrait>?>(null, serverId, traits) { value = hub.catalog(serverId, traits) }
    return catalog
}

/** The histories of some devices over a period, by device, and when they were read. */
private class Histories(val of: Map<Long, DeviceHistory>, val hours: Int, val now: Long, val outdoor: List<List<Double>>) {
    fun points(id: Long, field: String): List<List<Double>> = of[id]?.series?.get(field).orEmpty()
}

/** Those of the former period stay until the new ones are read; null before the first. */
@Composable
private fun rememberHistories(hub: Hub, serverId: String, ids: List<Long>, hours: Int, outdoorOf: Long?): Histories? {
    val last = {
        val all = ids.mapNotNull { id -> hub.last(serverId, Reads.deviceHistoryOver(id, hours))?.let { id to it } }.toMap()
        if (all.isEmpty()) null else Histories(all, hours, nowSeconds(), outdoorOf?.let { hub.last(serverId, Reads.outdoorHistory(hours, it)) }.orEmpty())
    }
    var read by remember(serverId, ids) { mutableStateOf(last()) }
    LaunchedEffect(serverId, ids, hours, outdoorOf) {
        last()?.let { read = it }
        while (true) {
            coroutineScope {
                val outdoor = async { outdoorOf?.let { hub.read(serverId, Reads.outdoorHistory(hours, it)).lastOrNull() }.orEmpty() }
                val all = ids.map { id -> async { hub.read(serverId, Reads.deviceHistoryOver(id, hours)).lastOrNull()?.let { id to it } } }.awaitAll().filterNotNull().toMap()
                // A read that failed leaves what is shown.
                if (all.isNotEmpty() || read == null) read = Histories(all, hours, nowSeconds(), outdoor.await())
            }
            // History points are written every 5 minutes.
            delay(300_000)
        }
    }
    return read
}

@Composable
private fun outdoorCurve(points: List<List<Double>>) =
    MeasureCurve("outdoor", stringResource(Res.string.detail_outdoor), "°C", Fz.colors.muted, points, dashed = true, off = true)

@Composable
private fun palette(): List<Color> =
    listOf(Fz.colors.heat, Fz.colors.fan, Fz.colors.cool, Fz.colors.success, Fz.colors.warning, MaterialTheme.colorScheme.primary, Fz.colors.dry)

@Composable
private fun measureColors(measures: List<Measure>): Map<String, Color> {
    val known = mapOf(
        "room_temp" to Fz.colors.heat, "temperature" to Fz.colors.heat, "setpoint" to MaterialTheme.colorScheme.primary,
        "humidity" to Fz.colors.cool, "power" to Fz.colors.warning,
    )
    val spare = listOf(Fz.colors.fan, Fz.colors.dry, Fz.colors.success, Fz.colors.shutter)
    var next = 0
    return measures.associate { m -> m.field to (known[m.field] ?: spare[next++ % spare.size]) }
}

/** The curves of a device over a period to choose. */
@Composable
private fun DeviceHistoryCard(d: DeviceView, measures: List<Measure>, histories: Histories?, hours: Int, onHours: (Int) -> Unit) {
    val history = histories?.of?.get(d.id)
    val colors = measureColors(measures)
    // A measure without a reading takes no axis nor chart.
    val read = measures.filter { histories?.points(d.id, it.field).orEmpty().isNotEmpty() }
    SectionCard {
        Text(stringResource(Res.string.zone_history_title), style = MaterialTheme.typography.titleMedium)
        PeriodChips(hours, history?.oldest, onHours)
        if (read.isEmpty()) Muted(stringResource(if (histories == null) Res.string.zone_history_loading else Res.string.zone_history_empty))
        deviceCharts(read).forEach { group ->
            val outdoor = histories?.outdoor.orEmpty().takeIf { group.any { m -> m.unit == "°C" } }.orEmpty()
            MeasureChart(
                curves = group.map { m -> MeasureCurve(m.field, m.label, m.unit, colors.getValue(m.field), histories!!.points(d.id, m.field), dashed = m.setpoint, step = m.setpoint) } +
                    listOfNotNull(outdoorCurve(outdoor).takeIf { outdoor.isNotEmpty() }),
                hours = histories!!.hours,
                now = histories.now,
                loading = false,
            )
        }
    }
}

/** The history of a device under the controls of its own screen; nothing until it has one. */
@Composable
fun DeviceHistorySection(serverId: String, d: DeviceView) {
    val hub = koinInject<Hub>()
    val measures = d.measures(rememberCatalog(hub, serverId, d.traits).orEmpty())
    if (measures.isEmpty()) return
    var hours by remember { mutableIntStateOf(Periods.DAY) }
    val histories = rememberHistories(hub, serverId, listOf(d.id), hours, outdoorOf = null)
    if (histories == null || measures.none { histories.points(d.id, it.field).isNotEmpty() }) return
    DeviceHistoryCard(d, measures, histories, hours) { hours = it }
}

private data class Tile(val label: String, val value: String)

/** The numbers of a device now, or the last ones known when it does not answer. */
@Composable
private fun tilesOf(d: DeviceView, catalog: List<CatalogTrait>, histories: Histories?, driven: Set<String>): List<Tile> {
    val out = mutableListOf<Tile>()
    for (id in d.traits) {
        val trait = catalog.traitOf(id) ?: continue
        for (f in trait.state) {
            if (f.name in driven || f.unit == "kWh") continue
            val summary = f.name == trait.ui?.primary && f.type != "string"
            if (!summary && (!f.isNumber || (!f.history && f.name != "battery"))) continue
            val value = if (d.available) d.state?.get(f.name) else histories?.points(d.id, f.name)?.lastOrNull()?.getOrNull(1)?.let(::JsonPrimitive)
            val label = f.label.text().ifEmpty { f.name }
            val shown = f.resolvedBy(d.state)
            val number = if (f.isNumber) (value as? JsonPrimitive)?.doubleOrNull else null
            val text = number?.let { measureText(it, shown.unit.orEmpty()) } ?: fieldText(shown, value) ?: continue
            if (out.none { it.label == label }) out += Tile(label, text)
        }
    }
    return out
}

@Composable
private fun Tiles(tiles: List<Tile>) {
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        tiles.chunked(2).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                row.forEach { t ->
                    Column(Modifier.weight(1f).background(Fz.colors.card, Fz.shapes.field).padding(horizontal = 16.dp, vertical = 12.dp)) {
                        Text(t.value, fontSize = 20.sp, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        Caption(t.label, maxLines = 1)
                    }
                }
                if (row.size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}

/** A device without a screen of its own: what it is now, its controls, its measures over time. */
@Composable
fun DeviceScreen(serverId: String, installationId: Long?, deviceId: Long, nav: HomeNav, onBack: () -> Unit) {
    val ctx = rememberDetailContext(serverId, installationId, nav)
    val hub = ctx.hub
    val d = ctx.devices.firstOrNull { it.id == deviceId }
    val room = ctx.rooms.firstOrNull { it.id == d?.roomId }
    Scaffold(topBar = {
        FzTopBar(d?.name.orEmpty(), listOfNotNull(room?.name, d?.let { brandOf(it.source) }).joinToString(" · ").ifEmpty { null }, onBack) {
            CommandIndicator(ctx.deviceStatus["$serverId/$deviceId"], Modifier.padding(end = 16.dp))
        }
    }) { padding ->
        if (d == null) {
            if (ctx.server.loaded) Muted(stringResource(Res.string.block_device_gone), Modifier.padding(padding).padding(16.dp))
            return@Scaffold
        }
        // What the catalog tells comes above the rest: nothing is shown before it.
        val catalog = rememberCatalog(hub, serverId, d.traits) ?: return@Scaffold
        val measures = d.measures(catalog)
        val climate = measures.any { it.key == TEMPERATURE_KEY } && !d.has(TraitIds.SOLAR_INVERTER)
        var hours by remember { mutableIntStateOf(Periods.DAY) }
        val histories = rememberHistories(hub, serverId, if (measures.isEmpty()) emptyList() else listOf(d.id), hours, installationId.takeIf { climate })
        // The last points, closer to now than those of a period.
        val seen by produceState<Long?>(null, serverId, d.id, measures.isEmpty()) {
            while (measures.isNotEmpty()) {
                runCatching { hub.api(serverId)?.deviceHistory(d.id, 1, 12) }.getOrNull()?.let { h -> value = h.series.values.mapNotNull { it.lastOrNull()?.firstOrNull() }.maxOrNull()?.toLong() }
                delay(60_000)
            }
        }
        val today by produceState<Double?>(null, serverId, d.id) {
            if (d.has(TraitIds.ENERGY_METER)) value = runCatching { hub.api(serverId)?.energyDay() }.getOrNull()?.totals?.consumers?.firstOrNull { it.deviceId == d.id }?.energy
        }
        val controls = if (d.available && d.deviceKind in WITHOUT_PAGE) controlsOf(d, catalog) else emptyList()
        val tiles = tilesOf(d, catalog, histories, controls.mapNotNullTo(HashSet()) { it.widget.field }) +
            listOfNotNull(today?.let { Tile(stringResource(Res.string.energy_today), formatEnergy(it)) })
        val page = d.deviceKind.controlsPage?.takeIf { it in ctx.pages }
        FzPullRefresh({ hub.reload(serverId) }, Modifier.fillMaxSize(), top = padding.calculateTopPadding()) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = padding.calculateTopPadding() + 4.dp, bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                if (!d.available) {
                    item(key = "silent", contentType = "notice") {
                        val last = histories?.of?.get(d.id)?.series?.values?.mapNotNull { it.lastOrNull()?.firstOrNull() }?.maxOrNull()?.toLong()
                        NoticeCard(
                            Notice(
                                key = "silent", icon = FzIcons.WifiOff, title = stringResource(Res.string.detail_silent),
                                text = last?.let { stringResource(Res.string.detail_last_reading, "${day(it)} ${clock(it)}") },
                            ),
                        )
                    }
                }
                if (tiles.isNotEmpty()) item(key = "tiles", contentType = "tiles") { Tiles(tiles) }
                if (controls.isNotEmpty()) {
                    item(key = "controls", contentType = "controls") { SectionCard { DeviceControls(d, controls, ctx) } }
                }
                if (measures.isNotEmpty()) {
                    item(key = "history", contentType = "history") { DeviceHistoryCard(d, measures, histories, hours) { hours = it } }
                }
                if (d.available) seen?.let { item(key = "seen", contentType = "note") { Caption(stringResource(Res.string.detail_last_reading, relativeTime(it))) } }
                if (page != null) {
                    item(key = "page", contentType = "page") {
                        OutlinedButton(onClick = { nav.openPage(page) }, shape = Fz.shapes.button) {
                            Icon(FzIcons.SlidersHorizontal, null, Modifier.size(18.dp))
                            Spacer(Modifier.width(8.dp))
                            Text(stringResource(Res.string.detail_open_controls))
                        }
                    }
                }
            }
        }
    }
}

/** The page with the controls of a kind: energy and plugs are not among those found by the traits. */
private val DeviceKind.controlsPage: AppPage?
    get() = page ?: when (pageId) {
        "energy" -> AppPage.Energy
        "plugs" -> AppPage.Plugs
        else -> null
    }

/** The kinds no page handles: their controls are on their detail. */
private val WITHOUT_PAGE = setOf(DeviceKind.Speaker, DeviceKind.Tv, DeviceKind.Other)

/** Its unit too when another chart has the same name (« Intensité » of a lamp and of a current). */
@Composable
private fun RoomChart.title(charts: List<RoomChart>): String = when {
    key == TEMPERATURE_KEY -> stringResource(Res.string.field_temperature)
    !generic -> lines.first().measure.label.let { name -> if (charts.any { it.key != key && !it.generic && it.lines.first().measure.label == name }) "$name ($unit)" else name }
    lines.size == 1 -> lines.first().device.name
    unit.isNotEmpty() -> stringResource(Res.string.detail_measures_in, unit)
    else -> stringResource(Res.string.detail_other_measures)
}

/** The devices a room shows: those of the cards, and those only measured. */
internal fun roomDevices(devices: List<DeviceView>, roomId: Long, catalog: List<CatalogTrait>): List<DeviceView> =
    devices
        .filter { it.roomId == roomId && (it.shownOnCards() || (!it.has(TraitIds.SOLAR_PANEL) && it.measures(catalog).isNotEmpty())) }
        .sortedWith(compareBy({ it.position }, { it.name }))

/** A room: a chart per measure with a curve per device, and its devices. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun RoomScreen(serverId: String, installationId: Long, roomId: Long, nav: HomeNav, onBack: () -> Unit) {
    val ctx = rememberDetailContext(serverId, installationId, nav)
    val hub = ctx.hub
    val room = ctx.rooms.firstOrNull { it.id == roomId }
    val inRoom = ctx.devices.filter { it.roomId == roomId }
    val catalog = rememberCatalog(hub, serverId, inRoom.flatMap { it.traits }.distinct().sorted())
    val devices = roomDevices(ctx.devices, roomId, catalog.orEmpty())
    val measured = devices.filter { it.measures(catalog.orEmpty()).isNotEmpty() }
    val charts = roomCharts(measured, catalog.orEmpty())
    var hours by remember { mutableIntStateOf(Periods.DAY) }
    var asked by remember { mutableStateOf(emptySet<String>()) }
    val histories = rememberHistories(hub, serverId, measured.map { it.id }, hours, installationId.takeIf { charts.any { it.key == TEMPERATURE_KEY } })
    // The zones tell apart how far back they go.
    val zones = measured.mapNotNull { ctx.zoneOf(it) }
    val zonesOldest by produceState<Long?>(null, serverId, zones.map { it.systemId to it.zoneId }) {
        value = zones.mapNotNull { z -> runCatching { hub.api(serverId)?.historyRange(z)?.oldest }.getOrNull() }.minOrNull()
    }
    val oldest = (histories?.of?.values?.mapNotNull { it.oldest }.orEmpty() + listOfNotNull(zonesOldest)).minOrNull()

    val read = charts.filter { c -> c.lines.any { l -> histories?.points(l.device.id, l.measure.field).orEmpty().isNotEmpty() } }
    // The devices of the charts always shown first, so that none of them share a colour.
    val coloured = read.sortedBy { it.extra }.flatMap { c -> c.lines.map { it.device.id } }.distinct()
    val palette = palette()
    val setpoints = charts.flatMap { it.lines }.filter { it.measure.setpoint }.map { it.device.id }.distinct().size
    val curve = { l: RoomLine ->
        MeasureCurve(
            id = "${l.device.id}.${l.measure.field}",
            label = if (!l.measure.setpoint) l.device.name else if (setpoints > 1) "${l.measure.label} · ${l.device.name}" else l.measure.label,
            unit = l.measure.unit,
            color = palette[coloured.indexOf(l.device.id).coerceAtLeast(0) % palette.size],
            points = histories?.points(l.device.id, l.measure.field).orEmpty(),
            dashed = l.measure.setpoint,
            step = l.measure.setpoint,
        )
    }
    val more = read.filter { it.extra && it.key !in asked }
    Scaffold(topBar = { FzTopBar(room?.name.orEmpty(), room?.let { pluralStringResource(Res.plurals.block_devices, devices.size, devices.size) }, onBack) }) { padding ->
        if (room == null) {
            if (ctx.server.loaded) Muted(stringResource(Res.string.detail_room_gone), Modifier.padding(padding).padding(16.dp))
            return@Scaffold
        }
        FzPullRefresh({ hub.reload(serverId) }, Modifier.fillMaxSize(), top = padding.calculateTopPadding()) {
            LazyColumn(
                Modifier.fillMaxSize(),
                contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = padding.calculateTopPadding() + 4.dp, bottom = 24.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                // Always there, first: the charts read later come under it, else the list would open past them.
                item(key = "periods", contentType = "periods") {
                    if (catalog == null || (histories == null && measured.isNotEmpty())) Muted(stringResource(Res.string.zone_history_loading))
                    else if (read.isNotEmpty()) PeriodChips(hours, oldest) { hours = it }
                }
                if (histories != null) {
                    items(read.filterNot { it in more }, key = { "chart-${it.key}" }, contentType = { "chart" }) { c ->
                        SectionCard {
                            Text(c.title(read), style = MaterialTheme.typography.titleMedium)
                            val outdoor = histories.outdoor.takeIf { c.key == TEMPERATURE_KEY && it.isNotEmpty() }
                            MeasureChart(c.lines.map(curve) + listOfNotNull(outdoor?.let { outdoorCurve(it) }), histories.hours, histories.now, loading = false)
                        }
                    }
                }
                item(key = "devices", contentType = "devices") {
                    DeviceGroupCard(stringResource(Res.string.block_group_devices), null) {
                        if (devices.isEmpty()) Muted(stringResource(Res.string.block_empty))
                        devices.forEach { DeviceEntry(it, ctx) }
                        if (devices.isNotEmpty() && catalog != null && (measured.isEmpty() || (histories != null && read.isEmpty()))) {
                            Row(Modifier.padding(vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                                Icon(FzIcons.Info, null, Modifier.size(16.dp), tint = Fz.colors.muted)
                                Spacer(Modifier.width(8.dp))
                                Muted(stringResource(Res.string.detail_no_measure))
                            }
                        }
                    }
                }
                if (more.isNotEmpty()) {
                    item(key = "more", contentType = "more") {
                        Column {
                            Caption(stringResource(Res.string.detail_also_show))
                            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                more.forEach { c ->
                                    AssistChip(onClick = { asked = asked + c.key }, label = { Text(c.title(read)) }, leadingIcon = { Icon(FzIcons.Plus, null, Modifier.size(16.dp)) })
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
