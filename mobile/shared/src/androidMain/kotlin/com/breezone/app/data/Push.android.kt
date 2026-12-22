package com.breezone.app.data

import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.provider.Settings
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import com.breezone.app.shared.R
import com.google.firebase.FirebaseApp
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.tasks.await
import kotlinx.coroutines.withTimeoutOrNull
import org.koin.android.ext.android.get
import java.security.SecureRandom

private const val CHANNEL = "automations"
private const val EXTRA_REFERENCE = "com.breezone.app.PUSH_REF"
private const val LINKS_KEY = "push"

class AndroidPush(private val context: Context, private val store: SecureStore) : PushPlatform {
    override val name = "android"
    override val available get() = FirebaseApp.getApps(context).isNotEmpty()

    override suspend fun allowed(): Boolean {
        val notifications = NotificationManagerCompat.from(context)
        val channel = notifications.getNotificationChannel(CHANNEL)
        return notifications.areNotificationsEnabled() && channel?.importance != NotificationManager.IMPORTANCE_NONE
    }

    override fun openSettings() {
        context.startActivity(
            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    }

    // Off in the manifest: Firebase draws no token before the user wants the notifications.
    override suspend fun token(): String = FirebaseMessaging.getInstance().run {
        isAutoInitEnabled = true
        token.await()
    }

    override suspend fun release() {
        FirebaseMessaging.getInstance().run {
            isAutoInitEnabled = false
            deleteToken().await()
        }
    }

    override fun randomKey() = ByteArray(32).also { SecureRandom().nextBytes(it) }

    override fun read() = store.get(LINKS_KEY)

    override fun write(links: String?) = if (links == null) store.remove(LINKS_KEY) else store.set(LINKS_KEY, links)
}

/** The app was opened by one of its notifications. */
fun PushLinks.opened(intent: Intent?) {
    intent?.getStringExtra(EXTRA_REFERENCE)?.let(::byReference)?.let { PushOpened.open(it.server) }
}

class PushService : FirebaseMessagingService() {
    override fun onMessageReceived(message: RemoteMessage) {
        val link = message.data["ref"]?.let(get<PushLinks>()::byReference) ?: return
        val content = try {
            decryptPush(message.data["data"].orEmpty(), link.key, link.reference)
        } catch (e: Exception) {
            return logError("a notification could not be read", e)
        }
        show(link, content)
    }

    override fun onNewToken(token: String) {
        // Without a server there is nobody to tell, and no reason to start the hub.
        if (get<PushLinks>().all.value.isEmpty()) return
        runBlocking { withTimeoutOrNull(15_000) { get<Push>().renewAll() } }
    }

    @SuppressLint("MissingPermission") // Without the permission, the system shows nothing.
    private fun show(link: PushLink, content: PushMessage) {
        val notifications = NotificationManagerCompat.from(this)
        notifications.createNotificationChannel(NotificationChannel(CHANNEL, getString(R.string.push_channel), NotificationManager.IMPORTANCE_HIGH))
        val id = (link.reference + content).hashCode()
        val open = packageManager.getLaunchIntentForPackage(packageName)?.putExtra(EXTRA_REFERENCE, link.reference)
        notifications.notify(
            id,
            NotificationCompat.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(link.title(content))
                .setContentText(content.body)
                .setStyle(NotificationCompat.BigTextStyle().bigText(content.body))
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setWhen(if (content.at > 0) content.at * 1000 else System.currentTimeMillis())
                .setShowWhen(true)
                .setAutoCancel(true)
                .apply { open?.let { setContentIntent(PendingIntent.getActivity(this@PushService, id, it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)) } }
                .build(),
        )
    }
}
