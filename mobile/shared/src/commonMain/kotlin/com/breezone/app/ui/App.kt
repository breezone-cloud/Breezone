package com.breezone.app.ui

import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalDensity
import com.breezone.app.data.ServerDevices
import androidx.compose.runtime.structuralEqualityPolicy
import androidx.compose.runtime.derivedStateOf
import coil3.ImageLoader
import coil3.compose.setSingletonImageLoaderFactory
import coil3.network.ktor3.KtorNetworkFetcherFactory
import coil3.request.crossfade
import io.ktor.client.HttpClient
import com.breezone.app.data.devicesOf
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.background
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import com.breezone.app.ui.screens.LocalBarPage
import com.breezone.app.ui.screens.PageChoice
import com.breezone.app.ui.screens.PagesScreen
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import kotlin.math.roundToInt
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.getString
import com.breezone.app.resources.demo_label
import com.breezone.app.data.Onboarding
import com.breezone.app.ui.screens.WelcomeScreen
import com.breezone.app.ui.screens.StoreUpdateDialog
import com.breezone.app.data.UpdateNeeded
import androidx.compose.runtime.setValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LifecycleEventEffect
import androidx.navigation.NavBackStackEntry
import androidx.navigation.NavDestination
import androidx.navigation.NavDestination.Companion.hasRoute
import androidx.navigation.NavGraphBuilder
import androidx.navigation.NavHostController
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.currentBackStackEntryAsState
import androidx.navigation.compose.rememberNavController
import androidx.navigation.toRoute
import com.breezone.app.data.CameraState
import com.breezone.app.data.CurrentInstallation
import com.breezone.app.data.DeviceView
import com.breezone.app.data.Hub
import com.breezone.app.data.InstallationMenu
import kotlinx.coroutines.withTimeoutOrNull
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.collectLatest
import com.breezone.app.data.PushOpened
import com.breezone.app.data.PhoneHome
import com.breezone.app.data.Push
import com.breezone.app.data.ServerState
import com.breezone.app.data.Appearance
import com.breezone.app.data.Telemetry
import com.breezone.app.ui.theme.isDark
import com.breezone.app.data.installation
import com.breezone.app.data.zoneRef
import com.breezone.app.resources.Res
import com.breezone.app.resources.privacy_ask_accept
import com.breezone.app.resources.privacy_ask_refuse
import com.breezone.app.resources.privacy_ask_text
import com.breezone.app.resources.privacy_ask_title
import com.breezone.app.resources.tab_installations
import com.breezone.app.ui.home.AppPage
import com.breezone.app.ui.home.ModulePageScreen
import com.breezone.app.ui.home.uiIcon
import com.breezone.app.ui.home.DeviceKind
import com.breezone.app.ui.home.DeviceScreen
import com.breezone.app.ui.home.RoomScreen
import com.breezone.app.ui.home.page
import com.breezone.app.ui.home.HomeBoard
import com.breezone.app.ui.home.HomeNav
import com.breezone.app.ui.home.PageBoard
import com.breezone.app.ui.home.PageContext
import com.breezone.app.ui.home.boardIcon
import com.breezone.app.ui.home.deviceKind
import com.breezone.app.ui.home3d.Home3dScreen
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.screens.AddServerScreen
import com.breezone.app.data.ConnectLinks
import kotlinx.coroutines.flow.filterNotNull
import com.breezone.app.ui.screens.CameraLiveScreen
import com.breezone.app.ui.screens.CamerasScreen
import com.breezone.app.ui.screens.ChargeProfilesScreen
import com.breezone.app.ui.screens.ChargingScreen
import com.breezone.app.ui.screens.ComfortProfilesScreen
import com.breezone.app.ui.screens.EnergyScreen
import com.breezone.app.ui.screens.LicensesScreen
import com.breezone.app.data.TraitIds
import com.breezone.app.ui.screens.HeaterRoomScreen
import com.breezone.app.ui.screens.HomeScreen
import com.breezone.app.ui.screens.heaterRoomKey
import com.breezone.app.ui.screens.InstallationScreen
import com.breezone.app.ui.screens.LightScreen
import com.breezone.app.ui.screens.LightsScreen
import com.breezone.app.ui.screens.SettingsScreen
import com.breezone.app.ui.screens.ShutterScreen
import com.breezone.app.ui.screens.ShuttersScreen
import com.breezone.app.ui.screens.PlugScreen
import com.breezone.app.ui.screens.PlugsScreen
import com.breezone.app.ui.screens.SolarScreen
import com.breezone.app.ui.screens.VentilationRoomScreen
import com.breezone.app.ui.screens.VentilationScreen
import com.breezone.app.ui.screens.ZoneScreen
import com.breezone.app.ui.theme.BreezoneTheme
import com.breezone.app.ui.theme.Fz
import kotlinx.serialization.Serializable
import org.jetbrains.compose.resources.StringResource
import org.jetbrains.compose.resources.stringResource
import org.koin.compose.koinInject

/** The list of the installations, to choose the one the app shows. */
@Serializable object HomeRoute
@Serializable object SettingsRoute
@Serializable object LicensesRoute
@Serializable object WelcomeRoute
@Serializable data class AddServerRoute(val reauthServerId: String? = null, val url: String? = null, val username: String? = null)
@Serializable data class HouseRoute(val serverId: String, val installationId: Long)
@Serializable data class InstallationRoute(val serverId: String, val installationId: Long)
@Serializable data class RoutinesRoute(val serverId: String, val installationId: Long)
@Serializable data class SchedulesRoute(val serverId: String, val installationId: Long)
@Serializable data class Home3dRoute(val serverId: String, val installationId: Long)
@Serializable object PagesRoute
@Serializable data class LightsRoute(val serverId: String)
@Serializable data class EnergyRoute(val serverId: String)
@Serializable data class SolarRoute(val serverId: String)
@Serializable data class ChargingRoute(val serverId: String)
@Serializable data class ChargeProfilesRoute(val serverId: String)
@Serializable data class ComfortProfilesRoute(val serverId: String)
@Serializable data class LightRoute(val serverId: String, val deviceId: Long)
@Serializable data class ShuttersRoute(val serverId: String)
@Serializable data class PlugsRoute(val serverId: String)
@Serializable data class ShutterRoute(val serverId: String, val deviceId: Long)
@Serializable data class PlugRoute(val serverId: String, val deviceId: Long)
@Serializable data class VentilationRoute(val serverId: String)
@Serializable data class VentilationRoomRoute(val serverId: String, val deviceId: Long)
@Serializable data class CamerasRoute(val serverId: String)
@Serializable data class CameraLiveRoute(val serverId: String, val deviceId: Long)
@Serializable data class ModulePageRoute(val serverId: String, val installationId: Long, val module: String, val page: String)
/** A dashboard added to the menu of the installation. */
@Serializable data class BoardRoute(val serverId: String, val installationId: Long, val board: String)
@Serializable data class DeviceRoute(val serverId: String, val deviceId: Long)
@Serializable data class RoomRoute(val serverId: String, val installationId: Long, val roomId: Long)
@Serializable data class HeaterRoomRoute(val serverId: String, val key: String)
@Serializable data class ZoneRoute(val serverId: String, val installationId: Long, val systemId: Long, val zoneId: Long)

/** The screen of a page of the bar, for the installation shown. */
internal fun AppPage.route(c: CurrentInstallation): Any = when (this) {
    AppPage.Home -> HouseRoute(c.serverId, c.installationId)
    AppPage.Home3d -> Home3dRoute(c.serverId, c.installationId)
    AppPage.Climate -> InstallationRoute(c.serverId, c.installationId)
    AppPage.Routines -> RoutinesRoute(c.serverId, c.installationId)
    AppPage.Schedules -> SchedulesRoute(c.serverId, c.installationId)
    AppPage.Energy -> EnergyRoute(c.serverId)
    AppPage.Solar -> SolarRoute(c.serverId)
    AppPage.Charging -> ChargingRoute(c.serverId)
    AppPage.Lights -> LightsRoute(c.serverId)
    AppPage.Shutters -> ShuttersRoute(c.serverId)
    AppPage.Plugs -> PlugsRoute(c.serverId)
    AppPage.Ventilation -> VentilationRoute(c.serverId)
    AppPage.Cameras -> CamerasRoute(c.serverId)
    AppPage.Settings -> SettingsRoute
}

/** `com.breezone.app.ui.HouseRoute/{serverId}/…` → `House`: the route without its arguments. */
private fun screenName(destination: NavDestination): String? =
    destination.route?.substringBefore('/')?.substringBefore('?')?.substringAfterLast('.')?.removeSuffix("Route")

/** Asked once: usage statistics are only sent once accepted (crash reports are on by default). */
@Composable
private fun UsageQuestion(telemetry: Telemetry) {
    AlertDialog(
        onDismissRequest = {},
        title = { Text(stringResource(Res.string.privacy_ask_title)) },
        text = { Text(stringResource(Res.string.privacy_ask_text)) },
        confirmButton = { TextButton(onClick = { telemetry.setUsage(true) }) { Text(stringResource(Res.string.privacy_ask_accept)) } },
        dismissButton = { TextButton(onClick = { telemetry.setUsage(false) }) { Text(stringResource(Res.string.privacy_ask_refuse)) } },
    )
}

/** An entry of the bottom bar: its words from the app's resources, or those of a module's page. */
private data class BarItem(val route: Any, val label: StringResource?, val icon: ImageVector, val text: String? = null)

/** What the bar shows, with every page there is to choose from and their usual order. */
private data class AppBar(val items: List<BarItem>, val choices: List<PageChoice> = emptyList(), val usual: List<String> = emptyList())

/** The pages of the installation shown; without one, its list and the settings. */
private fun appBar(
    servers: List<ServerState>,
    devices: Map<String, ServerDevices>,
    menus: Map<CurrentInstallation, InstallationMenu>,
    current: CurrentInstallation?,
): AppBar {
    val c = current ?: return AppBar(listOf(BarItem(HomeRoute, Res.string.tab_installations, FzIcons.House), BarItem(SettingsRoute, AppPage.Settings.label, AppPage.Settings.icon)))
    val inst = servers.installation(c.serverId, c.installationId)
    val ctx = PageContext(inst, servers.devicesOf(devices, c.serverId, c.installationId))
    val pages = AppPage.of(ctx)
    val item = { p: AppPage -> BarItem(p.route(c), p.label, p.icon) }
    // The home and the settings stay whatever the menu hides: the app starts from them.
    val sections = pages.filter { it.menuId != null && it != AppPage.Routines }.map { it.menuId!! to item(it) } +
        ctx.devices.pages.map { p ->
            "module:${p.module}/${p.id}" to BarItem(ModulePageRoute(c.serverId, c.installationId, p.module, p.id), null, uiIcon(p.icon), p.label.text())
        }
    val menu = menus[c] ?: InstallationMenu()
    val arranged = menu.ordered(sections) { id, b -> BarItem(BoardRoute(c.serverId, c.installationId, id), null, boardIcon(b.icon), b.name) }
    val followed = arranged + pages.filter { it == AppPage.Routines }.map { it.menuId!! to item(it) }
    val usual = followed.map { it.first }
    val all = menu.arranged(followed)
    val choices = all.map { (id, i) -> PageChoice(id, i.label, i.text, i.icon, shown = !menu.hides(id), i.route, menu.myBoard(id)) }
    return AppBar(listOf(item(AppPage.Home)) + all.filterNot { menu.hides(it.first) }.map { it.second } + item(AppPage.Settings), choices, usual)
}

/** Asked once per launch for each server whose API this app no longer speaks. */
@Composable
private fun StoreUpdateQuestion(hub: Hub) {
    val servers by hub.servers.collectAsState()
    var asked by remember { mutableStateOf(emptySet<String>()) }
    servers.firstOrNull { it.update == UpdateNeeded.App && it.account.id !in asked }?.let { s ->
        StoreUpdateDialog(s) { asked = asked + s.account.id }
    }
}

@Composable
fun App() {
    val http = koinInject<HttpClient>()
    // The covers of the music, through the app's own client (its engine, its language).
    setSingletonImageLoaderFactory { context ->
        ImageLoader.Builder(context).components { add(KtorNetworkFetcherFactory(httpClient = { http })) }.crossfade(true).build()
    }
    val appearance = koinInject<Appearance>()
    val theme by appearance.theme.collectAsState()
    val mode by appearance.mode.collectAsState()
    BreezoneTheme(theme, dark = mode.isDark()) {
        val hub = koinInject<Hub>()
        val onboarding = koinInject<Onboarding>()
        // Read only where they are needed: they change at each reading, the navigation does not.
        val servers by hub.servers.collectAsState()
        val devices by hub.devices.collectAsState()
        val current by hub.current.collectAsState()
        val snackbar = remember { SnackbarHostState() }
        LaunchedEffect(Unit) { hub.messages.collect { snackbar.showSnackbar(it) } }
        val phoneHome = koinInject<PhoneHome>()
        val resumed = rememberCoroutineScope()
        LifecycleEventEffect(Lifecycle.Event.ON_RESUME) {
            hub.refresh()
            phoneHome.checkSoon()
            resumed.launch { hub.current.value?.let { hub.refreshMenu(it) } }
        }
        // Created here: it tells the servers of a new token or of a server that left.
        koinInject<Push>()
        StoreUpdateQuestion(hub)
        InstallationNavigation(current) { nav ->
            val backStack by nav.currentBackStackEntryAsState()
            val destination = backStack?.destination
            // Computed once per installation: the saved servers are loaded synchronously by the Hub.
            val start: Any = remember { startRoute(hub.servers.value, current, onboarding.welcomed.value) }

            val menus by hub.menus.collectAsState()
            LaunchedEffect(current) {
                while (current?.let { hub.refreshMenu(it) } == false) delay(15_000)
            }
            LaunchedEffect(current) {
                while (current?.let { hub.refreshHome(it.serverId) } == false) delay(15_000)
            }

            // The same bar as long as its pages do: a new reading of the devices leaves the navigation alone.
            val bar by remember { derivedStateOf(structuralEqualityPolicy()) { appBar(servers, devices, menus, current) } }
            val items = bar.items
            // As states: the graph of the navigation is not built again when they change.
            val pageChoices by rememberUpdatedState(bar.choices)
            val usualOrder by rememberUpdatedState(bar.usual)
            val schedulesInBar by rememberUpdatedState(items.any { it.route is SchedulesRoute })
            val barItems by rememberUpdatedState(items)
            val inBar = remember { { entry: NavBackStackEntry -> barItems.any { it.isShown(entry) } } }
            // A page hidden, opened from a device or from the settings, keeps the bar: there is no other way out of it.
            val roots = items.map { it.route::class } + current?.let { c -> (AppPage.entries - AppPage.Schedules).map { it.route(c)::class } + ModulePageRoute::class + BoardRoute::class }.orEmpty()
            val onRoot = roots.any { destination?.hasRoute(it) == true } && !(current != null && destination?.hasRoute<HomeRoute>() == true)

            LaunchedEffect(nav) {
                ConnectLinks.pending.filterNotNull().collect { link ->
                    ConnectLinks.consume()
                    nav.navigate(AddServerRoute(url = link.url, username = link.username)) { launchSingleTop = true }
                }
            }
            val telemetry = koinInject<Telemetry>()
            val usage by telemetry.usage.collectAsState()
            LaunchedEffect(nav) {
                nav.currentBackStackEntryFlow.collect { entry ->
                    val name = screenName(entry.destination) ?: return@collect
                    val page = if (entry.destination.hasRoute<ModulePageRoute>()) entry.toRoute<ModulePageRoute>() else null
                    telemetry.screen(name, page?.let { mapOf("module" to it.module, "page" to it.page) }.orEmpty())
                }
            }
            if (telemetry.active && usage == null) UsageQuestion(telemetry)

            val choose: (String, Long) -> Unit = { serverId, id ->
                hub.select(serverId, id)
                nav.navigate(HouseRoute(serverId, id)) {
                    popUpTo(0) { inclusive = true }
                    launchSingleTop = true
                }
            }
            // A notification was tapped: the house of its server, as soon as this server has answered.
            LaunchedEffect(nav) {
                PushOpened.server.filterNotNull().collectLatest { serverId ->
                    val house = hub.current.value?.takeIf { it.serverId == serverId } ?: withTimeoutOrNull(15_000) {
                        hub.servers.mapNotNull { list -> list.firstOrNull { it.account.id == serverId }?.installations?.firstOrNull() }.first()
                    }?.let { CurrentInstallation(serverId, it.id) }
                    PushOpened.consume()
                    if (house != null) choose(house.serverId, house.installationId)
                }
            }
            val openDevice: (String, DeviceView) -> Unit = { serverId, d ->
                val c = current
                when (d.deviceKind) {
                    DeviceKind.Light -> nav.navigate(LightRoute(serverId, d.id))
                    DeviceKind.Shutter, DeviceKind.Window, DeviceKind.Door -> nav.navigate(ShutterRoute(serverId, d.id))
                    DeviceKind.Switch -> nav.navigate(PlugRoute(serverId, d.id))
                    DeviceKind.RoomAir -> nav.navigate(VentilationRoomRoute(serverId, d.id))
                    DeviceKind.Camera -> if (d.stateAs(CameraState.serializer())?.live == true) nav.navigate(CameraLiveRoute(serverId, d.id)) else c?.let { switchTo(nav, AppPage.Cameras.route(it)) }
                    DeviceKind.Climate -> if (d.has(TraitIds.CLIMATE_HEATER)) nav.navigate(HeaterRoomRoute(serverId, heaterRoomKey(d))) else {
                        val zone = d.zoneRef()
                        if (zone != null && d.installationId != null) nav.navigate(ZoneRoute(serverId, d.installationId, zone.first, zone.second))
                        else nav.navigate(DeviceRoute(serverId, d.id))
                    }
                    else -> nav.navigate(DeviceRoute(serverId, d.id))
                }
            }

            // What the cards of a page open: a page of the bar, a device, a zone, the charging profiles.
            val homeNav: (String) -> HomeNav = { serverId ->
                HomeNav(
                    openPage = { page -> current?.let { switchTo(nav, page.route(it)) } },
                    openDevice = { d -> openDevice(serverId, d) },
                    openZone = { z -> nav.navigate(ZoneRoute(serverId, z.installationId, z.systemId, z.zoneId)) },
                    openRoom = { id -> current?.let { nav.navigate(RoomRoute(serverId, it.installationId, id)) } },
                    openChargeProfiles = { nav.navigate(ChargeProfilesRoute(serverId)) },
                    openComfortProfiles = { nav.navigate(ComfortProfilesRoute(serverId)) },
                )
            }
            // The installation whose layouts the pages of a server keep: the one shown, if it is this server's.
            val layoutOf: (String) -> Long? = { serverId -> current?.takeIf { it.serverId == serverId }?.installationId }

            Scaffold(
                snackbarHost = { SnackbarHost(snackbar) },
                bottomBar = { if (onRoot) PageBar(nav, backStack, items) },
            ) { padding ->
                NavHost(
                    navController = nav,
                    startDestination = start,
                    modifier = (if (onRoot) PaddingValues(bottom = padding.calculateBottomPadding()) else PaddingValues(0.dp))
                        .let { bar -> Modifier.padding(bar).consumeWindowInsets(bar) },
                ) {
                    composable<HomeRoute> {
                        HomeScreen(
                            onOpenInstallation = choose,
                            onReauth = { nav.navigate(AddServerRoute(it)) },
                            onAddServer = { nav.navigate(AddServerRoute()) },
                        )
                    }
                    page<HouseRoute>(inBar) { entry ->
                        val r = entry.toRoute<HouseRoute>()
                        HomeBoard(
                            serverId = r.serverId,
                            installationId = r.installationId,
                            nav = homeNav(r.serverId),
                            onChoose = choose,
                            onReauth = { nav.navigate(AddServerRoute(it)) },
                        )
                    }
                    page<Home3dRoute>(inBar) { entry ->
                        val r = entry.toRoute<Home3dRoute>()
                        Home3dScreen(r.serverId, r.installationId, homeNav(r.serverId))
                    }
                    page<InstallationRoute>(inBar) { entry ->
                        val r = entry.toRoute<InstallationRoute>()
                        InstallationScreen(r.serverId, r.installationId, section = 0, onBack = null, nav = homeNav(r.serverId))
                    }
                    page<RoutinesRoute>(inBar) { entry ->
                        val r = entry.toRoute<RoutinesRoute>()
                        InstallationScreen(r.serverId, r.installationId, section = 1, onBack = null, nav = homeNav(r.serverId))
                    }
                    page<SchedulesRoute>(inBar) { entry ->
                        val r = entry.toRoute<SchedulesRoute>()
                        InstallationScreen(r.serverId, r.installationId, section = 2, onBack = { nav.popBackStack(); Unit }.takeIf { !schedulesInBar }, nav = homeNav(r.serverId))
                    }
                    page<EnergyRoute>(inBar) { entry ->
                        val id = entry.toRoute<EnergyRoute>().serverId
                        EnergyScreen(id, layoutOf(id), homeNav(id))
                    }
                    page<SolarRoute>(inBar) { entry ->
                        val id = entry.toRoute<SolarRoute>().serverId
                        SolarScreen(id, layoutOf(id), homeNav(id))
                    }
                    page<ChargingRoute>(inBar) { entry ->
                        val id = entry.toRoute<ChargingRoute>().serverId
                        ChargingScreen(id, layoutOf(id), homeNav(id))
                    }
                    composable<ChargeProfilesRoute> { entry ->
                        ChargeProfilesScreen(entry.toRoute<ChargeProfilesRoute>().serverId, onBack = { nav.popBackStack() })
                    }
                    composable<ComfortProfilesRoute> { entry ->
                        ComfortProfilesScreen(entry.toRoute<ComfortProfilesRoute>().serverId, onBack = { nav.popBackStack() })
                    }
                    page<LightsRoute>(inBar) { entry ->
                        val r = entry.toRoute<LightsRoute>()
                        LightsScreen(r.serverId, layoutOf(r.serverId), homeNav(r.serverId), onBack = null)
                    }
                    composable<LightRoute> { entry ->
                        val r = entry.toRoute<LightRoute>()
                        LightScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    page<ShuttersRoute>(inBar) { entry ->
                        val r = entry.toRoute<ShuttersRoute>()
                        ShuttersScreen(r.serverId, layoutOf(r.serverId), homeNav(r.serverId), onBack = null)
                    }
                    page<PlugsRoute>(inBar) { entry ->
                        val r = entry.toRoute<PlugsRoute>()
                        PlugsScreen(r.serverId, layoutOf(r.serverId), homeNav(r.serverId), onBack = null)
                    }
                    composable<PlugRoute> { entry ->
                        val r = entry.toRoute<PlugRoute>()
                        PlugScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    composable<ShutterRoute> { entry ->
                        val r = entry.toRoute<ShutterRoute>()
                        ShutterScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    page<ModulePageRoute>(inBar) { entry ->
                        val r = entry.toRoute<ModulePageRoute>()
                        ModulePageScreen(r.serverId, r.installationId, r.module, r.page, homeNav(r.serverId))
                    }
                    page<BoardRoute>(inBar) { entry ->
                        val r = entry.toRoute<BoardRoute>()
                        val name = menus[CurrentInstallation(r.serverId, r.installationId)]?.items?.firstOrNull { it.id == r.board }?.board?.name
                        PageBoard(r.serverId, r.installationId, r.board, name.orEmpty(), null, onBack = null, nav = homeNav(r.serverId), generated = { emptyList() }, own = true)
                    }
                    page<VentilationRoute>(inBar) { entry ->
                        val r = entry.toRoute<VentilationRoute>()
                        VentilationScreen(r.serverId, layoutOf(r.serverId), homeNav(r.serverId), onBack = null)
                    }
                    composable<VentilationRoomRoute> { entry ->
                        val r = entry.toRoute<VentilationRoomRoute>()
                        VentilationRoomScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    page<CamerasRoute>(inBar) { entry ->
                        val r = entry.toRoute<CamerasRoute>()
                        CamerasScreen(r.serverId, layoutOf(r.serverId), onLive = { nav.navigate(CameraLiveRoute(r.serverId, it)) })
                    }
                    composable<CameraLiveRoute> { entry ->
                        val r = entry.toRoute<CameraLiveRoute>()
                        CameraLiveScreen(r.serverId, r.deviceId, onBack = { nav.popBackStack() })
                    }
                    composable<DeviceRoute> { entry ->
                        val r = entry.toRoute<DeviceRoute>()
                        DeviceScreen(r.serverId, layoutOf(r.serverId), r.deviceId, homeNav(r.serverId), onBack = { nav.popBackStack() })
                    }
                    composable<RoomRoute> { entry ->
                        val r = entry.toRoute<RoomRoute>()
                        RoomScreen(r.serverId, r.installationId, r.roomId, homeNav(r.serverId), onBack = { nav.popBackStack() })
                    }
                    composable<HeaterRoomRoute> { entry ->
                        val r = entry.toRoute<HeaterRoomRoute>()
                        HeaterRoomScreen(r.serverId, r.key, onBack = { nav.popBackStack() }, onProfiles = { nav.navigate(ComfortProfilesRoute(r.serverId)) })
                    }
                    composable<ZoneRoute> { entry ->
                        val r = entry.toRoute<ZoneRoute>()
                        ZoneScreen(
                            r.serverId,
                            r.installationId,
                            r.systemId,
                            r.zoneId,
                            onBack = { nav.popBackStack() },
                            onProfiles = { nav.navigate(ComfortProfilesRoute(r.serverId)) },
                        )
                    }
                    composable<SettingsRoute> {
                        SettingsScreen(
                            onAddServer = { nav.navigate(AddServerRoute()) },
                            onReauth = { nav.navigate(AddServerRoute(it)) },
                            onLicenses = { nav.navigate(LicensesRoute) },
                            onPages = { nav.navigate(PagesRoute) }.takeIf { pageChoices.isNotEmpty() },
                        )
                    }
                    composable<PagesRoute> {
                        PagesScreen(
                            pageChoices,
                            onShow = { id, shown -> current?.let { hub.showPage(it, id, shown) } },
                            onArrange = { ids -> current?.let { hub.arrangePages(it, ids, usualOrder) } },
                            // The schedules keep a way back while they are not in the bar.
                            onOpen = { p -> if (p.route is SchedulesRoute && !p.shown) nav.navigate(p.route) else switchTo(nav, p.route) },
                            onSaveBoard = { id, board ->
                                val of = current
                                val saved = of?.let { hub.saveMyBoard(it, id, board) }
                                // A new one is empty: opened to be filled.
                                if (saved != null && id == null) switchTo(nav, BoardRoute(of.serverId, of.installationId, saved.id))
                                saved != null
                            },
                            onDeleteBoard = { id -> current?.let { hub.deleteMyBoard(it, id) } == true },
                            onBack = { nav.popBackStack() },
                        )
                    }
                    composable<LicensesRoute> { LicensesScreen(onBack = { nav.popBackStack() }) }
                    composable<WelcomeRoute> {
                        val scope = rememberCoroutineScope()
                        WelcomeScreen(
                            onConnect = {
                                onboarding.welcome()
                                nav.navigate(AddServerRoute())
                            },
                            onDemo = {
                                onboarding.welcome()
                                scope.launch {
                                    hub.startDemo(getString(Res.string.demo_label))
                                    nav.navigate(HomeRoute) {
                                        popUpTo(0) { inclusive = true }
                                        launchSingleTop = true
                                    }
                                }
                            },
                        )
                    }
                    composable<AddServerRoute> { entry ->
                        val r = entry.toRoute<AddServerRoute>()
                        AddServerScreen(
                            reauthServerId = r.reauthServerId,
                            linkUrl = r.url,
                            linkUsername = r.username,
                            canGoBack = servers.isNotEmpty() || nav.previousBackStackEntry != null,
                            onBack = { nav.popBackStack() },
                            onDone = {
                                nav.navigate(HomeRoute) {
                                    popUpTo(0) { inclusive = true }
                                    launchSingleTop = true
                                }
                            },
                        )
                    }
                }
            }
        }
    }
}

/** Where the app opens: the home of the installation shown, else the list of the installations. */
internal fun startRoute(servers: List<ServerState>, current: CurrentInstallation?, welcomed: Boolean = true): Any = when {
    servers.isEmpty() -> if (welcomed) AddServerRoute() else WelcomeRoute
    current != null && servers.any { it.account.id == current.serverId } -> HouseRoute(current.serverId, current.installationId)
    else -> HomeRoute
}

/**
 * A navigation of its own for each installation: the pages of the one left, and the state they
 * saved (see [switchTo]), cannot show for the one chosen.
 */
@Composable
internal fun InstallationNavigation(current: CurrentInstallation?, content: @Composable (NavHostController) -> Unit) {
    key(current) { content(rememberNavController()) }
}

/**
 * Goes to a page of the bar: the home stays at the root, and each page keeps where it was (its
 * scroll, an open detail) when it is left and found again.
 */
internal fun switchTo(nav: NavHostController, route: Any) {
    // The root is the home of the installation, or the list of the installations before one is chosen.
    val home = runCatching { nav.getBackStackEntry<HouseRoute>() }.isSuccess
    nav.navigate(route) {
        if (home) popUpTo<HouseRoute> { saveState = true } else popUpTo<HomeRoute> { saveState = true }
        launchSingleTop = true
        // The state is kept by route, not by its arguments: another dashboard would come back instead.
        restoreState = route !is BoardRoute
    }
}

/** The pages of the modules share a route, and so do the dashboards: told apart by its arguments. */
private fun BarItem.isShown(entry: NavBackStackEntry?): Boolean = when (route) {
    is ModulePageRoute -> entry?.destination?.hasRoute<ModulePageRoute>() == true && runCatching { entry.toRoute<ModulePageRoute>() }.getOrNull() == route
    is BoardRoute -> entry?.destination?.hasRoute<BoardRoute>() == true && runCatching { entry.toRoute<BoardRoute>() }.getOrNull() == route
    else -> entry?.destination?.hasRoute(route::class) == true
}

/**
 * A page the bottom bar may hold: when it does not, the page shows its own name. Asked of the page
 * itself: the one being left would otherwise change its top bar while it fades out.
 */
private inline fun <reified T : Any> NavGraphBuilder.page(noinline inBar: (NavBackStackEntry) -> Boolean, noinline content: @Composable (NavBackStackEntry) -> Unit) {
    composable<T> { entry -> CompositionLocalProvider(LocalBarPage provides inBar(entry)) { content(entry) } }
}

/**
 * The bottom bar: every page of the installation, in a row that scrolls sideways when they do not
 * all fit, the one shown highlighted and brought into view.
 */
@Composable
private fun PageBar(nav: NavHostController, shown: NavBackStackEntry?, items: List<BarItem>) {
    val scroll = rememberScrollState()
    val places = remember { mutableStateMapOf<Any, IntRange>() }
    val place = items.firstOrNull { it.isShown(shown) }?.let { places[it.route] }
    val viewport = scroll.viewportSize
    // Part of the next entry stays visible: it tells there are more.
    val margin = with(LocalDensity.current) { 32.dp.roundToPx() }
    LaunchedEffect(place, viewport) {
        if (place == null || viewport == 0) return@LaunchedEffect
        when {
            place.first < scroll.value -> scroll.animateScrollTo((place.first - margin).coerceAtLeast(0))
            place.last > scroll.value + viewport -> scroll.animateScrollTo(place.last + margin - viewport)
        }
    }
    Surface(Modifier.fillMaxWidth(), color = MaterialTheme.colorScheme.surfaceContainer) {
        // As wide as the screen at least: the entries share it when they all fit, else scroll.
        BoxWithConstraints(Modifier.windowInsetsPadding(WindowInsets.navigationBars)) {
        Row(
            Modifier
                .horizontalScroll(scroll)
                .widthIn(min = maxWidth)
                .padding(horizontal = 8.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceAround,
        ) {
            items.forEach { item ->
                val selected = item.isShown(shown)
                val color = if (selected) MaterialTheme.colorScheme.primary else Fz.colors.muted
                Column(
                    Modifier
                        .onPlaced { at -> at.positionInParent().x.roundToInt().let { places[item.route] = it..it + at.size.width } }
                        .widthIn(min = 68.dp)
                        .clip(RoundedCornerShape(16.dp))
                        .clickable(role = Role.Tab) { if (!selected) switchTo(nav, item.route) }
                        .padding(horizontal = 8.dp, vertical = 4.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                ) {
                    Row(
                        Modifier
                            .clip(RoundedCornerShape(16.dp))
                            .background(if (selected) MaterialTheme.colorScheme.primary.copy(alpha = 0.18f) else MaterialTheme.colorScheme.surfaceContainer)
                            .padding(horizontal = 16.dp, vertical = 4.dp),
                    ) {
                        Icon(item.icon, null, Modifier.size(22.dp), tint = color)
                    }
                    Text(item.text ?: item.label?.let { stringResource(it) }.orEmpty(), fontSize = 12.sp, color = color, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.padding(top = 4.dp))
                }
            }
        }
        }
    }
}
