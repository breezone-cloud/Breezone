package com.breezone.app.ui.home

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import com.breezone.app.data.CurrentInstallation
import com.breezone.app.data.Hub
import com.breezone.app.data.InstallationMenu
import com.breezone.app.data.Installation
import com.breezone.app.data.devicesOf
import com.breezone.app.data.ServerDevices
import com.breezone.app.data.PAGE_TRAITS
import com.breezone.app.resources.Res
import com.breezone.app.resources.board_icon_baby
import com.breezone.app.resources.board_icon_dashboard
import com.breezone.app.resources.board_icon_heart
import com.breezone.app.resources.board_icon_moon
import com.breezone.app.resources.board_icon_star
import com.breezone.app.resources.board_icon_sun
import com.breezone.app.resources.board_icon_tree
import com.breezone.app.resources.board_icon_tv
import com.breezone.app.resources.home3d_title
import com.breezone.app.resources.house_cameras
import com.breezone.app.resources.house_charging
import com.breezone.app.resources.house_climate
import com.breezone.app.resources.house_energy
import com.breezone.app.resources.house_lights
import com.breezone.app.resources.house_shutters
import com.breezone.app.resources.house_solar
import com.breezone.app.resources.house_title
import com.breezone.app.resources.house_ventilation
import com.breezone.app.resources.installation_tab_routines
import com.breezone.app.resources.installation_tab_schedules
import com.breezone.app.resources.kind_switches
import com.breezone.app.ui.screens.isPlugsDevice
import com.breezone.app.resources.tab_settings
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import org.jetbrains.compose.resources.StringResource
import org.koin.compose.koinInject

/** The devices of a server a screen of an installation shows (see [devicesOf]). */
@Composable
fun installationDevices(serverId: String, installationId: Long?): ServerDevices {
    val hub = koinInject<Hub>()
    val servers by hub.servers.collectAsState()
    val all by hub.devices.collectAsState()
    return remember(servers, all, serverId, installationId) { servers.devicesOf(all, serverId, installationId) }
}

/** What decides which pages an installation has: its zones, and the devices of its server's modules. */
data class PageContext(
    val installation: Installation?,
    val devices: ServerDevices,
)

/**
 * A page of the app, as an entry of the bottom bar. Each keeps its own screen; the bar shows those
 * the installation has, in this order.
 */
enum class AppPage(
    val label: StringResource,
    val icon: ImageVector,
    /** Its page in `PAGE_TRAITS` (`contracts/ui.json`): shown once a device has one of its traits. */
    val pageId: String? = null,
    /** How the menu of the installation names it, when it can be hidden. */
    val menuId: String? = pageId,
    /** Whether the installation has this page otherwise (the home and the settings always). */
    val shown: (PageContext) -> Boolean = { false },
) {
    Home(Res.string.house_title, FzIcons.House, shown = { true }),
    Home3d(Res.string.home3d_title, FzIcons.Rotate3d, menuId = "home_3d", shown = { it.devices.home != null }),
    Climate(Res.string.house_climate, FzIcons.Thermometer, "climate", shown = { it.installation?.airzone == true }),
    Energy(Res.string.house_energy, FzIcons.Zap, menuId = "energy", shown = { it.devices.modules.any { d -> d.role != null } || it.devices.linkyGrid }),
    Solar(Res.string.house_solar, FzIcons.SolarPanel, "solar"),
    Charging(Res.string.house_charging, FzIcons.PlugZap, "charging"),
    Lights(Res.string.house_lights, FzIcons.Lightbulb, "lights", shown = { it.devices.modules.any { d -> d.isLampPlug } }),
    Shutters(Res.string.house_shutters, FzIcons.Blinds, "shutters"),
    Plugs(Res.string.kind_switches, FzIcons.Power, menuId = "plugs", shown = { ctx -> ctx.devices.modules.any { isPlugsDevice(it) } }),
    Ventilation(Res.string.house_ventilation, FzIcons.Fan, "ventilation"),
    Cameras(Res.string.house_cameras, FzIcons.Cctv, "cameras"),
    Routines(Res.string.installation_tab_routines, FzIcons.Sparkles, menuId = "routines", shown = { it.installation != null }),
    Schedules(Res.string.installation_tab_schedules, FzIcons.CalendarClock, menuId = "schedules", shown = { it.installation != null }),
    Settings(Res.string.tab_settings, FzIcons.Settings, shown = { true }),
    ;

    companion object {
        fun of(ctx: PageContext) = entries.filter { page -> page.shown(ctx) || page.pageId?.let(ctx::gives) == true }
    }
}

/** The pages the menu of the installation hides: still reached from their devices, not offered. */
@Composable
fun hiddenPages(serverId: String, installationId: Long?): Set<AppPage> {
    val menus by koinInject<Hub>().menus.collectAsState()
    val menu = installationId?.let { menus[CurrentInstallation(serverId, it)] } ?: InstallationMenu()
    return AppPage.entries.filter { menu.hides(it.menuId) }.toSet()
}

data class BoardIcon(val icon: ImageVector, val label: StringResource)

/** The icons of the dashboards added to the menu (the web has the same). */
val BOARD_ICONS: Map<String, BoardIcon> = linkedMapOf(
    "dashboard" to BoardIcon(FzIcons.LayoutDashboard, Res.string.board_icon_dashboard),
    "moon" to BoardIcon(FzIcons.Moon, Res.string.board_icon_moon),
    "sun" to BoardIcon(FzIcons.Sun, Res.string.board_icon_sun),
    "tv" to BoardIcon(FzIcons.Tv, Res.string.board_icon_tv),
    "heart" to BoardIcon(FzIcons.Heart, Res.string.board_icon_heart),
    "star" to BoardIcon(FzIcons.Star, Res.string.board_icon_star),
    "baby" to BoardIcon(FzIcons.Baby, Res.string.board_icon_baby),
    "tree" to BoardIcon(FzIcons.TreePine, Res.string.board_icon_tree),
)

fun boardIcon(name: String): ImageVector = BOARD_ICONS[name]?.icon ?: FzIcons.LayoutDashboard

/** Whether a device of a module has a trait of the page, whatever its version. */
private fun PageContext.gives(page: String) = PAGE_TRAITS[page].orEmpty().any { name -> devices.modules.any { it.hasTrait(name) } }

/** The accent of a page, as its tile on the home shows it. */
@Composable
fun AppPage.color(): Color = when (this) {
    AppPage.Climate -> Fz.colors.heat
    AppPage.Energy, AppPage.Solar -> Fz.colors.warning
    AppPage.Lights -> Fz.colors.light
    AppPage.Shutters -> Fz.colors.shutter
    AppPage.Plugs -> Fz.colors.warning
    AppPage.Ventilation -> Fz.colors.air
    else -> androidx.compose.material3.MaterialTheme.colorScheme.primary
}
