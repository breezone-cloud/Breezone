package com.breezone.app.ui.home3d

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Text
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.ChargerShown
import com.breezone.app.data.DeviceView
import com.breezone.app.data.EnergyLive
import com.breezone.app.data.EnergyPowerState
import com.breezone.app.data.HomePlan
import com.breezone.app.data.HomeScenes
import com.breezone.app.data.HomeSceneRef
import com.breezone.app.data.Hub
import com.breezone.app.data.PlanRoom
import com.breezone.app.data.WeatherReport
import com.breezone.app.data.WeatherView
import com.breezone.app.data.logError
import com.breezone.app.resources.*
import com.breezone.app.ui.clock
import com.breezone.app.ui.components.DeviceGroupCard
import com.breezone.app.ui.components.IconBadge
import com.breezone.app.ui.components.deg
import com.breezone.app.ui.components.weatherLook
import com.breezone.app.ui.formatTemp
import com.breezone.app.ui.home.DeviceBlock
import com.breezone.app.ui.home.DeviceEntry
import com.breezone.app.ui.home.DeviceKind
import com.breezone.app.ui.home.HomeContext
import com.breezone.app.ui.home.HomeNav
import com.breezone.app.ui.home.deviceKind
import com.breezone.app.ui.home.icon
import com.breezone.app.ui.home.rememberDetailContext
import com.breezone.app.ui.home.zoneOf
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.nowSeconds
import com.breezone.app.ui.screens.Caption
import com.breezone.app.ui.screens.IconTextButton
import com.breezone.app.ui.screens.LightPanel
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.screens.chargerLabel
import com.breezone.app.ui.screens.formatPower
import com.breezone.app.ui.screens.setLight
import com.breezone.app.ui.theme.Fz
import io.github.erkko68.filament.compose.scene.Position
import io.github.erkko68.filament.compose.scene.anchorTo
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.repeatOnLifecycle
import androidx.compose.runtime.rememberUpdatedState
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlinx.datetime.TimeZone
import kotlinx.datetime.number
import kotlinx.datetime.toLocalDateTime
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.pluralStringResource
import org.jetbrains.compose.resources.stringArrayResource
import org.jetbrains.compose.resources.stringResource
import kotlin.math.PI
import kotlin.math.atan2
import kotlin.time.Instant

/** From this width the home fills the screen, its controls over it. */
private val WIDE = 720.dp
/** Lower, a phone on its side, there is no room for the clock. */
private val TALL = 480.dp

private sealed interface Drawn {
    data object Reading : Drawn
    data object Missing : Drawn
    data object Failed : Drawn
    class Ready(val home: SceneFile, val models: SceneFile) : Drawn
}

/** A device of the plan: where it is, and the furniture that is it, if any. */
private class Placed(val d: DeviceView, val level: String?, val building: String?, val room: PlanRoom?, val item: String? = null)

private sealed interface Chosen {
    data class Room(val id: String) : Chosen
    data class Device(val id: Long) : Chosen
}

/** The home in 3D, with what its devices do now; drawn on the web, looked at and driven here. */
@Composable
fun Home3dScreen(serverId: String, installationId: Long, nav: HomeNav) {
    val ctx = rememberDetailContext(serverId, installationId, nav)
    val hub = ctx.hub
    val home = ctx.server.home
    val drawn by rememberUpdatedState(home?.scene != null)
    val lifecycle = LocalLifecycleOwner.current
    // Drawn again on the web meanwhile, or its 3D file made at last.
    LaunchedEffect(serverId, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
                hub.refreshHome(serverId)
                delay(if (drawn) 60_000L else 10_000L)
            }
        }
    }
    val plan = home?.plan
    if (plan == null) {
        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { if (!ctx.server.loaded) CircularProgressIndicator() }
        return
    }
    var mode by rememberSaveable { mutableStateOf(Mode.Devices) }
    val sky = rememberSky(hub, serverId, installationId)
    Home(plan, rememberDrawn(hub, serverId, home.scene), sky, rememberLive(hub, serverId, mode), mode, { mode = it }, ctx)
}

private enum class Mode { Devices, Energy }

/** The figures of the energy, read often only while they are looked at. */
@Composable
private fun rememberLive(hub: Hub, serverId: String, mode: Mode): EnergyLive? {
    var live by remember(serverId) { mutableStateOf<EnergyLive?>(null) }
    val lifecycle = LocalLifecycleOwner.current
    LaunchedEffect(serverId, mode, lifecycle) {
        lifecycle.repeatOnLifecycle(Lifecycle.State.RESUMED) {
            while (true) {
                runCatching { hub.api(serverId)?.energyLive() }.getOrNull()?.let { live = it }
                delay(if (mode == Mode.Energy) 5_000 else 60_000)
            }
        }
    }
    return live
}

@Composable
private fun rememberDrawn(hub: Hub, serverId: String, scene: HomeSceneRef?): Drawn {
    val drawn by produceState<Drawn>(Drawn.Reading, serverId, scene) {
        if (scene == null) {
            value = Drawn.Missing
            return@produceState
        }
        val api = hub.api(serverId) ?: return@produceState
        value = try {
            val bytes = HomeScenes.load(serverId, scene, api::homeModel)
            withContext(Dispatchers.Default) { Drawn.Ready(readSceneFile(bytes), readSceneFile(Res.readBytes("files/home3d/devices.glb"))) }
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            logError("3D home not read", e)
            Drawn.Failed
        }
    }
    return drawn
}

/** The weather and the sun of now, where the home is. */
private class SkyNow(val view: WeatherView?, val at: Long) {
    val night get() = view?.sun?.let { s -> s.sunrise != null && s.sunset != null && at !in s.sunrise..s.sunset } == true
    /** None from a server that does not say where the sun is. */
    val state get() = view?.sun?.let { s -> if (s.elevation == null || s.azimuth == null) null else SkyState(skyKind(view.weather?.code), s.elevation, s.azimuth) }
}

@Composable
private fun rememberSky(hub: Hub, serverId: String, installationId: Long): SkyNow {
    var now by remember(installationId) { mutableStateOf(SkyNow(null, nowSeconds())) }
    LaunchedEffect(serverId, installationId) {
        while (true) {
            now = SkyNow(runCatching { hub.api(serverId)?.weather(installationId) }.getOrNull() ?: now.view, nowSeconds())
            delay(10 * 60_000L)
        }
    }
    return now
}

private fun placedOf(plan: HomePlan, devices: List<DeviceView>): List<Placed> {
    val byId = devices.associateBy { it.id }
    fun put(id: Long?, level: String?, x: Double, y: Double, item: String? = null) =
        byId[id]?.let { Placed(it, level, level?.let(plan::building)?.id, plan.level(level)?.roomAt(x, y), item) }
    val own = plan.devices.mapNotNull { put(it.deviceId, it.level, it.x, it.y) }
    val items = plan.site.items.mapNotNull { put(it.deviceId, null, it.x, it.y, it.id) } +
        plan.buildings.flatMap { b -> b.levels.flatMap { l -> l.items.mapNotNull { put(it.deviceId, l.id, it.x, it.y, it.id) } } }
    val seen = own.mapTo(HashSet()) { it.d.id }
    return own + items.filter { seen.add(it.d.id) }
}

private val DeviceView.lit get() = available && isLamp && liveLook(this, null).on

@Composable
private fun Home(plan: HomePlan, drawn: Drawn, sky: SkyNow, live: EnergyLive?, mode: Mode, onMode: (Mode) -> Unit, ctx: HomeContext) {
    var wanted by rememberSaveable { mutableStateOf(plan.buildings.first().entrance?.id ?: SITE) }
    // The plan may have changed since: a floor that is gone shows the land.
    val view = if (plan.building(wanted) != null) wanted else SITE
    var chosen by remember { mutableStateOf<Chosen?>(null) }
    var full by rememberSaveable { mutableStateOf(false) }
    val placed = remember(plan, ctx.devices) { placedOf(plan, ctx.devices) }
    val energy = remember(plan, live, placed, ctx.devices) { homeEnergy(plan, live, ctx.devices, placed.associate { it.d.id to it.room?.id }) }
    val powered = energy.takeIf { mode == Mode.Energy }
    val weather by ctx.hub.homeWeather.collectAsState()
    val rooms = remember(plan) { plan.buildings.flatMap { b -> b.levels.flatMap { it.rooms } }.associateBy { it.id } }
    val nameOf = { r: PlanRoom -> ctx.rooms.firstOrNull { it.id == r.roomId }?.name ?: r.name }

    fun devicesIn(room: PlanRoom): List<DeviceView> {
        val here = placed.associateBy { it.d.id }
        return ctx.devices.filter { d -> here[d.id]?.let { it.room?.id == room.id } ?: (room.roomId != null && d.roomId == room.roomId) }
    }
    val show = { id: Long ->
        val x = placed.firstOrNull { it.d.id == id }
        if (x != null && view != SITE && view != x.building) wanted = x.level ?: SITE
        chosen = Chosen.Device(id)
    }
    val go = { to: String ->
        wanted = to
        chosen = null
    }
    val inside = ctx.copy(nav = ctx.nav.copy(openDevice = { show(it.id) }, openZone = { z -> ctx.devices.firstOrNull { d -> ctx.isZone(d, z.systemId, z.zoneId) }?.let { show(it.id) } }))

    val stage: @Composable (Modifier) -> Unit = { modifier ->
        when (drawn) {
            is Drawn.Ready -> Stage(
                plan, drawn, view, sky.night, sky.state.takeIf { weather }, powered, placed, ::devicesIn, nameOf, chosen, modifier,
                onView = go, onDevice = show,
                // Touched again, it leaves its place to the figures.
                onRoom = { chosen = Chosen.Room(it).takeIf { r -> powered == null || r != chosen } },
            )
            Drawn.Reading -> Box(modifier, contentAlignment = Alignment.Center) { CircularProgressIndicator() }
            else -> Box(modifier.padding(24.dp), contentAlignment = Alignment.Center) {
                Text(
                    stringResource(if (drawn == Drawn.Missing) Res.string.home3d_not_ready else Res.string.home3d_failed),
                    textAlign = TextAlign.Center, style = MaterialTheme.typography.bodyMedium, color = Fz.colors.muted,
                )
            }
        }
    }
    val room = (chosen as? Chosen.Room)?.let { rooms[it.id] }
    val device = (chosen as? Chosen.Device)?.let { c -> placed.firstOrNull { it.d.id == c.id }?.d ?: ctx.devices.firstOrNull { it.id == c.id } }
    val roomName = device?.let { d -> placed.firstOrNull { it.d.id == d.id }?.room?.let(nameOf) }

    val modes: @Composable (Modifier) -> Unit = { modifier ->
        if (energy != null) Modes(mode, modifier) {
            chosen = null
            onMode(it)
        }
    }
    val chip: @Composable (Modifier) -> Unit = { modifier -> sky.view?.weather?.let { SkyChip(it, weather, modifier) { ctx.hub.showHomeWeather(!weather) } } }
    val energyPanel: @Composable (HomeEnergy) -> Unit = { now -> EnergyPanel(now, usesFirst = view != SITE) { id -> rooms[id]?.let(nameOf) } }

    BoxWithConstraints(Modifier.fillMaxSize()) {
        val half = maxHeight * 0.42f
        if (maxWidth >= WIDE) {
            stage(Modifier.fillMaxSize())
            Column(Modifier.align(Alignment.TopStart).windowInsetsPadding(WindowInsets.statusBars).padding(24.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (this@BoxWithConstraints.maxHeight >= TALL) Clock()
                chip(Modifier)
            }
            modes(Modifier.align(Alignment.TopCenter).windowInsetsPadding(WindowInsets.statusBars).padding(16.dp).width(300.dp))
            Places(plan, view, column = true, Modifier.align(Alignment.BottomStart).padding(16.dp), go)
            Box(Modifier.align(Alignment.BottomEnd).padding(16.dp).width(340.dp).heightIn(max = maxHeight * 0.7f)) {
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    when {
                        device != null -> DeviceCard(device, roomName, inside, onDetail = { ctx.nav.openDevice(device) })
                        room != null -> RoomCard(nameOf(room), devicesIn(room), inside)
                        powered != null -> energyPanel(powered)
                    }
                }
            }
        } else {
            Column(Modifier.fillMaxSize().windowInsetsPadding(WindowInsets.statusBars)) {
                Row(Modifier.fillMaxWidth().padding(start = 20.dp, end = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Text(stringResource(Res.string.home3d_title), Modifier.weight(1f), style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold)
                    IconButton(onClick = { full = !full }) {
                        Icon(if (full) FzIcons.Minimize2 else FzIcons.Maximize2, stringResource(if (full) Res.string.home3d_reduce else Res.string.home3d_full), Modifier.size(20.dp), tint = Fz.colors.muted)
                    }
                }
                modes(Modifier.fillMaxWidth().padding(horizontal = 16.dp).padding(bottom = 8.dp))
                Box(Modifier.fillMaxWidth().weight(1f)) {
                    stage(Modifier.fillMaxSize())
                    chip(Modifier.align(Alignment.TopStart).padding(12.dp))
                    Places(plan, view, column = false, Modifier.align(Alignment.BottomCenter).padding(10.dp), go)
                }
                if (!full) {
                    Column(
                        Modifier.fillMaxWidth().heightIn(max = half).verticalScroll(rememberScrollState()).padding(12.dp),
                    ) {
                        when {
                            room != null -> RoomCard(nameOf(room), devicesIn(room), inside)
                            powered != null -> energyPanel(powered)
                            else -> Summary(placed.map { it.d })
                        }
                    }
                } else Spacer(Modifier.height(12.dp))
            }
            if (device != null) DeviceSheet(onDismiss = { chosen = null }) {
                DeviceCard(device, roomName, inside, onDetail = { ctx.nav.openDevice(device) })
            }
        }
    }
}

private fun HomeContext.isZone(d: DeviceView, system: Long, zone: Long) = zoneOf(d)?.let { it.systemId == system && it.zoneId == zone } == true

/** The 3D view, and over it what it names: the rooms, the buildings, the devices. */
@Composable
private fun Stage(
    plan: HomePlan,
    drawn: Drawn.Ready,
    view: String,
    night: Boolean,
    sky: SkyState?,
    energy: HomeEnergy?,
    placed: List<Placed>,
    devicesIn: (PlanRoom) -> List<DeviceView>,
    nameOf: (PlanRoom) -> String,
    chosen: Chosen?,
    modifier: Modifier,
    onView: (String) -> Unit,
    onRoom: (String) -> Unit,
    onDevice: (Long) -> Unit,
) {
    val camera = rememberHomeCamera()
    val layout = remember(plan, drawn, view) { HomeLayout(plan, drawn.home.places, view) }
    // Without a car on the plan, its line goes to its charger.
    val charger = remember(layout, placed) {
        val p = plan.devices.firstOrNull { p -> placed.any { it.d.id == p.deviceId && it.d.hasTrait("ev.charger") } }
        p?.let { layout.world(it.level ?: SITE, it.x.toFloat(), 1f, it.y.toFloat()) }?.let { (x, y, z) -> listOf(x - layout.land.x, y, z - layout.land.z) }
    }
    val staged = energy?.staged()
    val state = remember(layout, night, sky, staged, placed) {
        val byId = placed.associateBy { it.d.id }
        val items = plan.site.items + plan.buildings.flatMap { b -> b.levels.flatMap { it.items } }
        StageState(
            layout, night,
            devices = plan.devices.mapNotNull { p ->
                val d = byId[p.deviceId]?.d ?: return@mapNotNull null
                val live = liveLook(d, p.look).copy(aim = p.aim)
                val level = plan.level(p.level)
                StagedDevice(d.id, p.level ?: SITE, if (p.level == null) SITE else level?.roomAt(p.x, p.y)?.id, standOf(p, live.look, level), live)
            },
            items = items.mapNotNull { i -> byId[i.deviceId]?.d?.let { i.id to liveLook(it, null).copy(aim = i.aim) } }.toMap(),
            turned = items.filter { it.deviceId in byId }.associate { it.id to it.rot },
            sky = sky, energy = staged, charger = charger,
        )
    }
    val tap = remember(layout, camera) {
        { at: Offset ->
            when (val hit = layout.touched(plan, camera, at)) {
                is Touched.View -> onView(hit.id)
                is Touched.Room -> onRoom(hit.id)
                null -> {}
            }
        }
    }
    var shown by remember { mutableStateOf(false) }
    Box(modifier.clipToBounds().turns(camera, tap)) {
        HomeStage(drawn.home, drawn.models, state, camera, Modifier.fillMaxSize()) { shown = true }
        if (!shown) {
            Box(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background), contentAlignment = Alignment.Center) { CircularProgressIndicator() }
            return@Box
        }
        val at = { p: Triple<Float, Float, Float> -> Modifier.anchorTo(camera.state, Position(p.first, p.second, p.third)) }
        val places = drawn.home.places
        if (layout.site) {
            val north = plan.site.north
            Tag(Modifier.align(Alignment.TopEnd).windowInsetsPadding(WindowInsets.statusBars).padding(12.dp)) {
                Icon(
                    FzIcons.Navigation, null,
                    Modifier.size(16.dp).graphicsLayer {
                        val (eye, target) = camera.state.eye to camera.state.target
                        // The arrow of the icon points to the top right.
                        rotationZ = (north + atan2(eye.x - target.x, eye.z - target.z) * 180 / PI).toFloat() - 45f
                    },
                    tint = MaterialTheme.colorScheme.primary,
                )
                Text("N", color = Color.White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            }
            if (energy == null) places.buildings.forEach { b ->
                val own = plan.buildings.firstOrNull { it.id == b.id } ?: return@forEach
                val (x0, z0, x1, z1) = b.box
                layout.world(b.id, (x0 + x1) / 2, b.high + 1.1f, (z0 + z1) / 2)?.let { p ->
                    val lit = placed.count { it.building == b.id && it.d.lit }
                    Label(own.name, lit.takeIf { it > 0 }?.let { lights(it) }, lit > 0, false, at(p)) { onView(own.entrance?.id ?: b.id) }
                }
            }
        }
        layout.level?.let { level ->
            plan.level(level.id)?.rooms?.forEach { r ->
                val place = places.rooms.firstOrNull { it.id == r.id } ?: return@forEach
                val devices = devicesIn(r)
                val lit = devices.count { it.lit }
                val temperature = temperatureOf(devices)
                val text = if (energy != null) energy.rooms[r.id]?.let { formatPower(it) }
                else listOfNotNull(temperature?.let { formatTemp(it) }, lit.takeIf { it > 0 }?.let { lights(it) }).joinToString(" · ").ifEmpty { null }
                layout.world(level.id, place.at[0], place.at[1], place.at[2])?.let { p ->
                    Label(nameOf(r), text, lit > 0 && energy == null, chosen == Chosen.Room(r.id), at(p)) { onRoom(r.id) }
                }
            }
        }
        if (energy != null) {
            if (layout.site) {
                val spots = remember(places, charger, layout) {
                    val own = places.energy?.labels.orEmpty().filterValues { it.size == 3 }
                    Flow.entries.mapNotNull { f ->
                        (own[f.id] ?: if (f == Flow.Car) charger else null)?.let { layout.world(SITE, it[0], it[1], it[2]) }?.let { f to it }
                    }.toMap()
                }
                EnergyTags(energy, camera, spots) { (plan.building(places.energy?.building) ?: plan.buildings.first()).let { onView(it.entrance?.id ?: it.id) } }
            }
            return@Box
        }
        val shown = { frame: String? ->
            when {
                layout.site -> frame == null
                layout.level != null -> frame == view
                else -> plan.building(frame)?.id == view
            }
        }
        state.devices.forEach { d ->
            val x = placed.first { it.d.id == d.id }
            if (!shown(x.level)) return@forEach
            val on = chosen == Chosen.Device(d.id)
            // The lamps are seen by their light, and touched by their room.
            if (x.d.isLamp && !on) return@forEach
            layout.world(d.frame, d.at.x, d.at.y + if (d.live.look == "shutter") 1.2f else 0.3f, d.at.z)?.let { p ->
                Pin(x.d.deviceKind.icon, x.d.name, d.live, on, at(p)) { onDevice(d.id) }
            }
        }
        places.items.forEach { i ->
            val live = state.items[i.id] ?: return@forEach
            val (id, car) = (plan.site.items + plan.buildings.flatMap { b -> b.levels.flatMap { it.items } }).firstOrNull { it.id == i.id }?.let { it.deviceId to (it.kind == "car") } ?: return@forEach
            val d = placed.firstOrNull { it.d.id == id }?.d ?: return@forEach
            val on = chosen == Chosen.Device(d.id)
            if (!shown(i.frame.takeIf { it != SITE }) || (d.isLamp && !on)) return@forEach
            layout.world(i.frame, (i.lo[0] + i.hi[0]) / 2, i.hi[1] + 0.25f, (i.lo[2] + i.hi[2]) / 2)?.let { p ->
                if (car && live.charge != null) CarTag(live.charge, d, at(p)) { onDevice(d.id) }
                else Pin(d.deviceKind.icon, d.name, live, on, at(p)) { onDevice(d.id) }
            }
        }
    }
}

private sealed interface Touched {
    data class View(val id: String) : Touched
    data class Room(val id: String) : Touched
}

/** What a finger points at: a building on the land, a floor of a building, a room of a floor. */
private fun HomeLayout.touched(plan: HomePlan, camera: HomeCamera, at: Offset): Touched? {
    fun roomOn(b: SceneBuilding, l: SceneLevel): PlanRoom? {
        val p = camera.meet(at, heightOf(l)) ?: return null
        val (x, z) = within(b, p.x, p.z)
        return plan.level(l.id)?.roomAt(x.toDouble(), z.toDouble())
    }
    if (!site) {
        val b = building ?: return null
        level?.let { l -> return roomOn(b, l)?.let { Touched.Room(it.id) } }
        return b.levels.asReversed().firstOrNull { it.h != null && roomOn(b, it) != null }?.let { Touched.View(it.id) }
    }
    val p = camera.meet(at, 1.5f) ?: return null
    val (_, own) = plan.buildings.mapNotNull { own ->
        val b = buildingOf(own.id) ?: return@mapNotNull null
        val (x, z) = within(b, p.x, p.z)
        (b to own).takeIf { x in b.box[0]..b.box[2] && z in b.box[1]..b.box[3] }
    }.firstOrNull() ?: return null
    return Touched.View(own.entrance?.id ?: own.id)
}

private fun temperatureOf(devices: List<DeviceView>): Double? = devices.filter { it.available && it.deviceKind in setOf(DeviceKind.Climate, DeviceKind.Sensor) }
    .mapNotNull { d -> (d.state?.get("room_temp") ?: d.state?.get("temperature"))?.toString()?.toDoubleOrNull() }
    .takeIf { it.isNotEmpty() }?.average()

@Composable
private fun lights(n: Int) = pluralStringResource(Res.plurals.home3d_lights, n, n)

private val GLASS = Color(0xE60B111E)
private val EDGE = Color(0x33FFFFFF)

@Composable
internal fun Tag(modifier: Modifier = Modifier, edge: Color = EDGE, onClick: (() -> Unit)? = null, content: @Composable () -> Unit) {
    val shape = RoundedCornerShape(12.dp)
    Column(
        modifier.clip(shape).background(GLASS).border(1.dp, edge, shape).let { if (onClick != null) it.clickable(onClick = onClick) else it }
            .padding(horizontal = 9.dp, vertical = 4.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) { content() }
}

/** What the home shows: its devices, or its energy. */
@Composable
private fun Modes(mode: Mode, modifier: Modifier, onChoose: (Mode) -> Unit) {
    val shape = RoundedCornerShape(14.dp)
    Row(modifier.clip(shape).background(Fz.colors.card).padding(4.dp)) {
        listOf(
            Triple(Mode.Devices, FzIcons.LayoutGrid, Res.string.home3d_devices),
            Triple(Mode.Energy, FzIcons.Zap, Res.string.home3d_energy),
        ).forEach { (id, icon, name) ->
            val on = id == mode
            val color = if (on) MaterialTheme.colorScheme.onSurface else Fz.colors.muted
            Row(
                Modifier.weight(1f).clip(RoundedCornerShape(11.dp)).background(if (on) MaterialTheme.colorScheme.background else Color.Transparent)
                    .selectable(on, role = Role.Tab) { onChoose(id) }.padding(vertical = 9.dp),
                horizontalArrangement = Arrangement.spacedBy(7.dp, Alignment.CenterHorizontally), verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(icon, null, Modifier.size(16.dp), tint = color)
                Text(stringResource(name), color = color, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1)
            }
        }
    }
}

/** The weather of now; a tap shows it on the home, or not. */
@Composable
private fun SkyChip(report: WeatherReport, shown: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val (icon, label) = weatherLook(report.code)
    val action = stringResource(if (shown) Res.string.home3d_weather_hide else Res.string.home3d_weather_show)
    Tag(modifier.semantics { onClick(action, null) }, onClick = onClick) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Icon(if (shown) icon else FzIcons.EyeOff, null, Modifier.size(16.dp), tint = if (shown) MaterialTheme.colorScheme.primary else Color.White.copy(alpha = 0.6f))
            Text(deg(report.temperature), color = Color.White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            Text(stringResource(label), color = Color.White.copy(alpha = if (shown) 1f else 0.6f), fontSize = 13.sp, maxLines = 1)
        }
    }
}

@Composable
private fun Label(name: String, text: String?, lit: Boolean, chosen: Boolean, modifier: Modifier, onClick: () -> Unit) {
    Tag(modifier, if (chosen) MaterialTheme.colorScheme.primary else if (lit) Fz.colors.light.copy(alpha = 0.7f) else EDGE, onClick) {
        Text(name, color = Color.White, fontSize = 12.sp, lineHeight = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
        if (text != null) Text(text, color = Color.White.copy(alpha = 0.75f), fontSize = 11.sp, lineHeight = 13.sp, maxLines = 1)
    }
}

@Composable
private fun Pin(icon: ImageVector, name: String, live: LiveLook, chosen: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val primary = MaterialTheme.colorScheme.primary
    val tint = when {
        chosen -> MaterialTheme.colorScheme.onPrimary
        live.alert -> MaterialTheme.colorScheme.error
        live.on && live.look in setOf("ac", "ac_vent", "ac_ceiling", "radiator", "towel_rail", "stove", "stove_insert", "thermostat") -> live.tone
        live.on -> primary
        else -> Color.White.copy(alpha = 0.75f)
    }
    Box(modifier.size(30.dp).clip(CircleShape).background(if (chosen) primary else GLASS).border(1.dp, EDGE, CircleShape).clickable(onClick = onClick), contentAlignment = Alignment.Center) {
        Icon(icon, name, Modifier.size(16.dp), tint = tint)
    }
}

/** Over a car: what its charger does. */
@Composable
private fun CarTag(charge: ChargerShown, d: DeviceView, modifier: Modifier, onClick: () -> Unit) {
    val power = d.stateAs(EnergyPowerState.serializer())?.power?.takeIf { it > 0 }
    Tag(modifier, onClick = onClick) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Icon(FzIcons.Car, null, Modifier.size(16.dp), tint = charge.tint ?: Color.White.copy(alpha = 0.75f))
            Text(listOfNotNull(chargerLabel(charge), power?.let(::formatPower)).joinToString(" · "), color = Color.White, fontSize = 12.sp, maxLines = 1)
        }
    }
}

/** The land, the buildings and the floors: in a row under the view, or in a column on a large screen. */
@Composable
private fun Places(plan: HomePlan, view: String, column: Boolean, modifier: Modifier, onChoose: (String) -> Unit) {
    val building = plan.building(view)
    val all = stringResource(Res.string.home3d_all)
    val land = stringResource(Res.string.home3d_land)
    val floors = building?.takeIf { it.levels.size > 1 }?.let { b -> listOf(b.id to all) + b.levels.asReversed().map { it.id to it.name } }.orEmpty()
    val choices = when {
        building == null -> listOf(SITE to land) + plan.buildings.map { (it.entrance?.id ?: it.id) to it.name }
        else -> listOf(SITE to land) + floors.ifEmpty { listOf(view to building.name) }
    }
    val shape = RoundedCornerShape(16.dp)
    val frame = modifier.clip(shape).background(GLASS).border(1.dp, EDGE, shape)
    val chips: @Composable () -> Unit = {
        choices.forEach { (id, name) ->
            val on = id == view
            Text(
                name,
                Modifier.clip(RoundedCornerShape(12.dp)).background(if (on) MaterialTheme.colorScheme.primary else Color.Transparent).clickable { onChoose(id) }
                    .padding(horizontal = 13.dp, vertical = 8.dp),
                color = if (on) MaterialTheme.colorScheme.onPrimary else Color.White.copy(alpha = 0.85f),
                fontSize = 13.sp, fontWeight = FontWeight.Medium, maxLines = 1,
            )
        }
    }
    if (column) Column(frame.padding(5.dp).widthIn(min = 120.dp)) { chips() }
    else Row(frame.horizontalScroll(rememberScrollState()).padding(4.dp)) { chips() }
}

@Composable
private fun RoomCard(name: String, devices: List<DeviceView>, ctx: HomeContext) {
    val lit = devices.filter { it.lit && it.usable }
    DeviceGroupCard(name, null, trailing = {
        if (lit.isNotEmpty()) IconTextButton(FzIcons.Power, stringResource(Res.string.installation_all_off), onClick = {
            lit.forEach { ctx.hub.setLight(ctx.serverId, it, buildJsonObject { put("on", false) }) }
        })
    }) {
        if (devices.isEmpty()) Muted(stringResource(Res.string.block_empty))
        devices.forEach { d -> DeviceEntry(d, ctx) }
    }
}

@Composable
private fun DeviceCard(d: DeviceView, room: String?, ctx: HomeContext, onDetail: () -> Unit) {
    Column {
        if (d.isLamp) LightPanel(ctx.serverId, listOf(d), d.name, room, temperature = true, colors = true) else DeviceBlock(d.id, ctx)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
            IconTextButton(FzIcons.ChevronRight, stringResource(Res.string.home3d_detail), onDetail, MaterialTheme.colorScheme.primary)
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DeviceSheet(onDismiss: () -> Unit, content: @Composable () -> Unit) {
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberBottomSheetState(SheetValue.Hidden, setOf(SheetValue.Hidden, SheetValue.Expanded))) {
        Column(Modifier.padding(horizontal = 12.dp).padding(bottom = 20.dp)) { content() }
    }
}

@Composable
private fun Summary(devices: List<DeviceView>) {
    val climate = devices.filter { it.deviceKind == DeviceKind.Climate }
    val lamps = devices.filter { it.isLamp }
    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        if (lamps.isNotEmpty()) lamps.count { it.lit }.let { n ->
            Tile(FzIcons.Lightbulb, Fz.colors.light, n > 0, stringResource(Res.string.house_lights), pluralStringResource(Res.plurals.home3d_lit, n, n), Modifier.weight(1f))
        }
        if (climate.isNotEmpty()) climate.count { liveLook(it, null).on }.let { n ->
            Tile(FzIcons.Thermometer, Fz.colors.cool, n > 0, stringResource(Res.string.home3d_climate), stringResource(Res.string.home3d_running, n), Modifier.weight(1f))
        }
    }
}

@Composable
private fun Tile(icon: ImageVector, color: Color, active: Boolean, title: String, text: String, modifier: Modifier) {
    Column(modifier.clip(RoundedCornerShape(24.dp)).background(Fz.colors.card).padding(14.dp)) {
        IconBadge(icon, color, active = active)
        Spacer(Modifier.height(10.dp))
        Text(title, style = MaterialTheme.typography.titleSmall, maxLines = 1)
        Caption(text)
    }
}

@Composable
private fun Clock() {
    val now by produceState(nowSeconds()) {
        while (true) {
            value = nowSeconds()
            delay((60 - value % 60) * 1_000)
        }
    }
    val date = Instant.fromEpochSeconds(now).toLocalDateTime(TimeZone.currentSystemDefault())
    val color = MaterialTheme.colorScheme.onBackground
    Column {
        Text(clock(now), color = color, fontSize = 48.sp, lineHeight = 50.sp, fontWeight = FontWeight.Bold)
        Text("${stringArrayResource(Res.array.days_names).getOrElse(date.dayOfWeek.ordinal) { "" }} ${date.day} ${stringArrayResource(Res.array.months_short).getOrElse(date.month.number - 1) { "" }}", color = color, fontSize = 15.sp)
    }
}
