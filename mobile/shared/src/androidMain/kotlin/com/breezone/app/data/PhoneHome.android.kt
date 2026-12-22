package com.breezone.app.data

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.koin.core.component.KoinComponent
import org.koin.core.component.get
import java.net.HttpURLConnection
import java.net.Inet4Address
import java.net.URL
import java.util.concurrent.TimeUnit

private const val LINKS_KEY = "home"
private const val CHECK = "home-check"
private const val HOURLY = "home-hourly"

/** Android wakes the app when a network comes up: no position is needed. */
class AndroidHome(private val context: Context, private val store: SecureStore) : HomePlatform {
    private val connectivity = context.getSystemService(ConnectivityManager::class.java)

    override val zones = false

    // Not the active network: with a VPN on, that is the VPN.
    @Suppress("DEPRECATION")
    private fun wifi(): Network? = connectivity.allNetworks.firstOrNull { network ->
        connectivity.getNetworkCapabilities(network)?.let {
            (it.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || it.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)) && !it.hasTransport(NetworkCapabilities.TRANSPORT_VPN)
        } == true
    }

    internal fun onWifi() = wifi() != null

    override suspend fun wifiAddress(): String? = wifi()?.let(connectivity::getLinkProperties)
        ?.linkAddresses?.map { it.address }?.firstOrNull { it is Inet4Address && it.isSiteLocalAddress }?.hostAddress

    override suspend fun readOnWifi(url: String): String? = withContext(Dispatchers.IO) {
        runCatching {
            val connection = checkNotNull(wifi()).openConnection(URL(url)) as HttpURLConnection
            connection.connectTimeout = 4_000
            connection.readTimeout = 4_000
            connection.instanceFollowRedirects = false
            try {
                if (connection.responseCode == 200) connection.inputStream.reader().use { it.readText() } else null
            } finally {
                connection.disconnect()
            }
        }.getOrNull()
    }

    override fun zoneAllowed() = false

    override suspend fun askZone() = false

    override fun openSettings() = Unit

    override fun read() = store.get(LINKS_KEY)

    override fun write(links: String?) = if (links == null) store.remove(LINKS_KEY) else store.set(LINKS_KEY, links)

    /** Asked again at each start of the app: a restart of the phone or an update forgets it. */
    fun start() {
        val links = links()
        if (links.isNotEmpty()) watch(links)
    }

    override fun watch(links: List<HomeLink>) {
        // One request per kind of network: leaving is seen when the mobile network takes over.
        listOf(NetworkCapabilities.TRANSPORT_WIFI, NetworkCapabilities.TRANSPORT_CELLULAR).forEach { transport ->
            val mutable = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) PendingIntent.FLAG_MUTABLE else 0
            val intent = PendingIntent.getBroadcast(context, transport, Intent(context, NetworkReceiver::class.java), PendingIntent.FLAG_UPDATE_CURRENT or mutable)
            runCatching {
                if (links.isEmpty()) {
                    connectivity.unregisterNetworkCallback(intent)
                } else {
                    val request = NetworkRequest.Builder().addTransportType(transport).addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).build()
                    connectivity.registerNetworkCallback(request, intent)
                }
            }.onFailure { logError("the changes of network", it) }
        }
        val work = WorkManager.getInstance(context)
        if (links.isEmpty()) {
            work.cancelUniqueWork(CHECK)
            work.cancelUniqueWork(HOURLY)
        } else {
            // For a change the system would not have told.
            work.enqueueUniquePeriodicWork(
                HOURLY,
                ExistingPeriodicWorkPolicy.KEEP,
                PeriodicWorkRequestBuilder<HomeWorker>(1, TimeUnit.HOURS).setConstraints(online).build(),
            )
        }
    }
}

private val online = Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()

/** A network has just come up. */
class NetworkReceiver : BroadcastReceiver(), KoinComponent {
    override fun onReceive(context: Context, intent: Intent) {
        val request = OneTimeWorkRequestBuilder<HomeWorker>().setConstraints(online)
        if (get<AndroidHome>().onWifi()) {
            // Before Android 12, an urgent work would show a notification.
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) request.setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
        } else {
            // A Wi-Fi lost for a few seconds is not a departure.
            request.setInitialDelay(1, TimeUnit.MINUTES)
        }
        WorkManager.getInstance(context).enqueueUniqueWork(CHECK, ExistingWorkPolicy.REPLACE, request.build())
    }
}

/** The phone restarted or the app was updated: starting the app is enough (`AndroidHome.start`). */
class RestartReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) = Unit
}

class HomeWorker(context: Context, parameters: WorkerParameters) : CoroutineWorker(context, parameters), KoinComponent {
    override suspend fun doWork(): Result {
        if (get<AndroidHome>().links().isNotEmpty()) get<PhoneHome>().checkAll()
        return Result.success()
    }
}
