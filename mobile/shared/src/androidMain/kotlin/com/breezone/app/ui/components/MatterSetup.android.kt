package com.breezone.app.ui.components

import android.app.Activity
import android.app.Service
import android.content.ComponentName
import android.content.Intent
import android.os.Build
import android.os.IBinder
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.ActivityResult
import androidx.activity.result.IntentSenderRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import com.breezone.app.data.ThreadCredentials
import com.breezone.app.data.logError
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.home.matter.Matter
import com.google.android.gms.home.matter.commissioning.CommissioningCompleteMetadata
import com.google.android.gms.home.matter.commissioning.CommissioningRequest
import com.google.android.gms.home.matter.commissioning.CommissioningRequestMetadata
import com.google.android.gms.home.matter.commissioning.CommissioningService
import com.google.android.gms.threadnetwork.ThreadBorderAgent
import com.google.android.gms.threadnetwork.ThreadNetwork
import com.google.android.gms.threadnetwork.ThreadNetworkCredentials
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.tasks.await

/** What hands a device to Breezone while the system's screen is shown; read by [MatterCommissioningService]. */
internal object MatterHandover {
    @Volatile
    var current: (suspend (Long, String) -> Boolean)? = null
}

@Composable
actual fun rememberMatterSetup(): MatterSetup? {
    val context = LocalContext.current
    val pending = remember { arrayOfNulls<CompletableDeferred<ActivityResult>>(1) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.StartIntentSenderForResult()) { pending[0]?.complete(it) }
    val available = remember(context) {
        // The commissioning API needs Android 8.1 and Google Play Services.
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.O_MR1 && GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(context) == ConnectionResult.SUCCESS
    }
    if (!available) return null
    return remember(context, launcher) {
        object : MatterSetup {
            override suspend fun storeThreadNetwork(credentials: ThreadCredentials) {
                val agent = ThreadBorderAgent.newBuilder(hexBytes(credentials.borderAgent)).build()
                ThreadNetwork.getClient(context).addCredentials(agent, ThreadNetworkCredentials.fromActiveOperationalDataset(hexBytes(credentials.dataset))).await()
            }

            override suspend fun commission(handOver: suspend (passcode: Long, address: String) -> Boolean): Boolean {
                var added = false
                MatterHandover.current = { passcode, address -> handOver(passcode, address).also { added = it } }
                try {
                    val request = CommissioningRequest.builder().setCommissioningService(ComponentName(context, MatterCommissioningService::class.java)).build()
                    val sender = Matter.getCommissioningClient(context).commissionDevice(request).await()
                    val result = CompletableDeferred<ActivityResult>().also { pending[0] = it }
                    launcher.launch(IntentSenderRequest.Builder(sender).build())
                    return result.await().resultCode == Activity.RESULT_OK && added
                } finally {
                    MatterHandover.current = null
                    pending[0] = null
                }
            }
        }
    }
}

/**
 * Called by Google Play Services once the device is on the network, with a window open for another
 * controller: Breezone takes it over there.
 */
class MatterCommissioningService : Service(), CommissioningService.Callback {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private lateinit var delegate: CommissioningService

    override fun onCreate() {
        super.onCreate()
        delegate = CommissioningService.Builder(this).setCallback(this).build()
    }

    override fun onBind(intent: Intent): IBinder = delegate.asBinder()

    override fun onCommissioningRequested(metadata: CommissioningRequestMetadata) {
        scope.launch {
            val handOver = MatterHandover.current
            val address = metadata.networkLocation.ipAddress.hostAddress?.substringBefore('%')
            val taken = handOver != null && address != null && runCatching { handOver(metadata.passcode, address) }.onFailure { logError("matter handover", it) }.getOrDefault(false)
            if (taken) {
                delegate.sendCommissioningComplete(CommissioningCompleteMetadata.Builder().build())
            } else {
                delegate.sendCommissioningError(CommissioningService.CommissioningError.OTHER)
            }
        }
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }
}
