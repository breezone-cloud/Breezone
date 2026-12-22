@file:OptIn(ExperimentalForeignApi::class)

package com.breezone.app.data

import io.ktor.client.HttpClient
import io.ktor.client.request.get
import io.ktor.client.statement.bodyAsText
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.alloc
import kotlinx.cinterop.allocPointerTo
import kotlinx.cinterop.memScoped
import kotlinx.cinterop.pointed
import kotlinx.cinterop.ptr
import kotlinx.cinterop.reinterpret
import kotlinx.cinterop.toKString
import kotlinx.cinterop.value
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.koin.mp.KoinPlatform
import platform.CoreLocation.CLCircularRegion
import platform.CoreLocation.CLLocationCoordinate2DMake
import platform.CoreLocation.CLLocationManager
import platform.CoreLocation.CLLocationManagerDelegateProtocol
import platform.CoreLocation.CLRegion
import platform.CoreLocation.CLRegionState
import platform.CoreLocation.kCLAuthorizationStatusAuthorizedAlways
import platform.CoreLocation.kCLAuthorizationStatusAuthorizedWhenInUse
import platform.CoreLocation.kCLAuthorizationStatusNotDetermined
import platform.Foundation.NSURL
import platform.UIKit.UIApplication
import platform.UIKit.UIApplicationOpenSettingsURLString
import platform.UIKit.UIApplicationState
import platform.UIKit.UIBackgroundTaskInvalid
import platform.darwin.NSObject
import platform.darwin.freeifaddrs
import platform.darwin.getifaddrs
import platform.darwin.ifaddrs
import platform.posix.AF_INET
import platform.posix.sockaddr_in

private const val LINKS_KEY = "home"
private const val REGION = "home:"

/** Smaller, iOS misses it: it places the phone from the Wi-Fi networks and the antennas around. */
private const val RADIUS = 150.0

/** iOS only wakes the app around a place, given to the system and to nobody else. */
class IosHome(private val store: SecureStore, private val http: () -> HttpClient) : HomePlatform {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private val delegate = ZoneDelegate { server, inside -> tell(server, inside) }
    private val manager by lazy { CLLocationManager().also { it.delegate = delegate } }

    override val zones get() = CLLocationManager.isMonitoringAvailableForClass(CLCircularRegion.`class`()!!)

    override suspend fun wifiAddress(): String? = memScoped {
        val list = allocPointerTo<ifaddrs>()
        if (getifaddrs(list.ptr) != 0) return null
        try {
            var next = list.value
            while (next != null) {
                val card = next.pointed
                val address = card.ifa_addr
                if (address != null && card.ifa_name?.toKString() == "en0" && address.pointed.sa_family.toInt() == AF_INET) {
                    val ip = address.reinterpret<sockaddr_in>().pointed.sin_addr.s_addr
                    return (0..3).joinToString(".") { ((ip shr (8 * it)) and 0xffu).toString() }
                }
                next = card.ifa_next
            }
            null
        } finally {
            freeifaddrs(list.value)
        }
    }

    override suspend fun readOnWifi(url: String): String? = withTimeoutOrNull(4_000) { runCatching { http().get(url).bodyAsText() }.getOrNull() }

    override fun zoneAllowed() = manager.authorizationStatus == kCLAuthorizationStatusAuthorizedAlways

    /** iOS asks in two times: "While using", then "Always". */
    override suspend fun askZone(): Boolean = withContext(Dispatchers.Main) {
        if (manager.authorizationStatus == kCLAuthorizationStatusNotDetermined) {
            manager.requestWhenInUseAuthorization()
            while (manager.authorizationStatus == kCLAuthorizationStatusNotDetermined) delay(200)
        }
        if (manager.authorizationStatus == kCLAuthorizationStatusAuthorizedWhenInUse) {
            delay(500)
            manager.requestAlwaysAuthorization()
            // Asked once only: refused before, iOS shows nothing. The app is inactive while it asks.
            withTimeoutOrNull(2_000) { while (active()) delay(100) }
            while (!active()) delay(200)
            delay(300)
        }
        zoneAllowed()
    }

    private fun active() = UIApplication.sharedApplication.applicationState == UIApplicationState.UIApplicationStateActive

    override fun openSettings() {
        NSURL.URLWithString(UIApplicationOpenSettingsURLString)?.let { UIApplication.sharedApplication.openURL(it, emptyMap<Any?, Any>(), null) }
    }

    override fun read() = store.get(LINKS_KEY)

    override fun write(links: String?) = if (links == null) store.remove(LINKS_KEY) else store.set(LINKS_KEY, links)

    /** At each launch, the one by the system for a zone included: it then tells what happened. */
    fun start() {
        val links = links()
        if (links.any { it.watched }) watch(links)
    }

    override fun watch(links: List<HomeLink>) {
        scope.launch {
            val wanted = links.filter { it.watched }.associateBy { REGION + it.server }
            val watched = manager.monitoredRegions.mapNotNull { it as? CLCircularRegion }.filter { it.identifier.startsWith(REGION) }
            watched.filter { it.identifier !in wanted }.forEach { manager.stopMonitoringForRegion(it) }
            wanted.forEach { (id, link) ->
                val center = CLLocationCoordinate2DMake(link.latitude!!, link.longitude!!)
                val region = CLCircularRegion(center = center, radius = RADIUS, identifier = id)
                // The same name replaces the one before.
                manager.startMonitoringForRegion(region)
                manager.requestStateForRegion(region)
            }
        }
    }

    /** iOS gives a few seconds: more are asked for while the server is told. */
    private fun tell(server: String, inside: Boolean) {
        val app = UIApplication.sharedApplication
        var task = UIBackgroundTaskInvalid
        val end = {
            if (task != UIBackgroundTaskInvalid) app.endBackgroundTask(task)
            task = UIBackgroundTaskInvalid
        }
        task = app.beginBackgroundTaskWithExpirationHandler { end() }
        scope.launch {
            try {
                val home = KoinPlatform.getKoin().get<PhoneHome>()
                if (home.links.value.none { it.server == server && it.inside == inside }) home.zoneChanged(server, inside)
            } finally {
                end()
            }
        }
    }
}

private class ZoneDelegate(private val changed: (String, Boolean) -> Unit) : NSObject(), CLLocationManagerDelegateProtocol {
    // Also called when it enters and leaves, besides the answers to `requestStateForRegion`.
    override fun locationManager(manager: CLLocationManager, didDetermineState: CLRegionState, forRegion: CLRegion) {
        val server = forRegion.identifier.takeIf { it.startsWith(REGION) }?.removePrefix(REGION) ?: return
        when (didDetermineState) {
            CLRegionState.CLRegionStateInside -> changed(server, true)
            CLRegionState.CLRegionStateOutside -> changed(server, false)
            else -> Unit
        }
    }
}

/** Called by the app delegate at launch. */
@Suppress("unused") // Called from Swift.
fun homeStarted() = KoinPlatform.getKoin().get<IosHome>().start()
