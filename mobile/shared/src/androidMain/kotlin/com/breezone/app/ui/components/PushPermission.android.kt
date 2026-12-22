package com.breezone.app.ui.components

import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.platform.LocalContext
import androidx.core.app.NotificationManagerCompat
import kotlinx.coroutines.CompletableDeferred

@Composable
actual fun rememberPushPermission(): suspend () -> Boolean {
    val context = LocalContext.current
    val pending = remember { arrayOfNulls<CompletableDeferred<Boolean>>(1) }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { pending[0]?.complete(it) }
    return remember(context, launcher) {
        suspend {
            val allowed = { NotificationManagerCompat.from(context).areNotificationsEnabled() }
            // Before Android 13 the notifications are allowed unless the user turned them off.
            if (!allowed() && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                val answer = CompletableDeferred<Boolean>().also { pending[0] = it }
                launcher.launch(Manifest.permission.POST_NOTIFICATIONS)
                answer.await()
            }
            allowed()
        }
    }
}
