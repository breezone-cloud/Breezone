package com.breezone.app.data

import com.breezone.app.resources.Res
import com.breezone.app.resources.push_no_answer
import com.russhwolf.settings.ExperimentalSettingsApi
import com.russhwolf.settings.ExperimentalSettingsImplementation
import com.russhwolf.settings.KeychainSettings
import kotlinx.cinterop.ExperimentalForeignApi
import kotlinx.cinterop.addressOf
import kotlinx.cinterop.usePinned
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.jetbrains.compose.resources.getString
import org.koin.mp.KoinPlatform
import platform.Foundation.CFBridgingRetain
import platform.Foundation.NSBundle
import platform.Foundation.NSData
import platform.Foundation.NSError
import platform.Foundation.NSURL
import platform.Security.SecRandomCopyBytes
import platform.Security.errSecSuccess
import platform.Security.kSecAttrAccessGroup
import platform.Security.kSecAttrAccessible
import platform.Security.kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
import platform.Security.kSecAttrService
import platform.Security.kSecRandomDefault
import platform.UIKit.UIApplication
import platform.UIKit.UIApplicationOpenSettingsURLString
import platform.UIKit.registerForRemoteNotifications
import platform.UserNotifications.UNAuthorizationStatusAuthorized
import platform.UserNotifications.UNAuthorizationStatusProvisional
import platform.UserNotifications.UNUserNotificationCenter
import swiftPMImport.Breezone.shared.FIRApp
import swiftPMImport.Breezone.shared.FIRMessaging
import kotlin.coroutines.resume

private const val LINKS_KEY = "links"

/** This build has a Firebase configuration (GoogleService-Info.plist). */
internal val hasFirebase: Boolean get() = NSBundle.mainBundle.pathForResource("GoogleService-Info", ofType = "plist") != null

/** Shared by the reports and the notifications, whichever comes first. */
@OptIn(ExperimentalForeignApi::class)
internal fun configureFirebase() {
    if (FIRApp.defaultApp() == null) FIRApp.configure()
}

/** The address Apple gives this phone, handed over by the app delegate (iOSApp.swift). */
internal object ApplePush {
    var pending: CompletableDeferred<NSData>? = null
}

@OptIn(ExperimentalForeignApi::class, ExperimentalSettingsImplementation::class, ExperimentalSettingsApi::class)
class IosPush : PushPlatform {
    // Shared with the notification extension alone, and readable while the phone is locked.
    private val keychain by lazy {
        val group = NSBundle.mainBundle.objectForInfoDictionaryKey("BreezonePushKeychainGroup") as? String
        KeychainSettings(
            kSecAttrService to CFBridgingRetain("com.breezone.app.push"),
            kSecAttrAccessGroup to CFBridgingRetain(group),
            kSecAttrAccessible to kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
        )
    }

    override val name = "ios"
    override val available get() = hasFirebase

    override suspend fun allowed(): Boolean = suspendCancellableCoroutine { done ->
        UNUserNotificationCenter.currentNotificationCenter().getNotificationSettingsWithCompletionHandler { settings ->
            val status = settings?.authorizationStatus
            done.resume(status == UNAuthorizationStatusAuthorized || status == UNAuthorizationStatusProvisional)
        }
    }

    override fun openSettings() {
        NSURL.URLWithString(UIApplicationOpenSettingsURLString)?.let { UIApplication.sharedApplication.openURL(it, emptyMap<Any?, Any>(), null) }
    }

    // Off in Info.plist: Firebase draws no token before the user wants the notifications.
    override suspend fun token(): String = withContext(Dispatchers.Main) {
        configureFirebase()
        val messaging = FIRMessaging.messaging()
        val address = CompletableDeferred<NSData>().also { ApplePush.pending = it }
        UIApplication.sharedApplication.registerForRemoteNotifications()
        messaging.setAPNSToken(withTimeoutOrNull(20_000) { address.await() } ?: error(getString(Res.string.push_no_answer)))
        messaging.setAutoInitEnabled(true)
        suspendCancellableCoroutine { done ->
            messaging.tokenWithCompletion { token, error ->
                done.resumeWith(if (token != null) Result.success(token) else Result.failure(failure(error)))
            }
        }
    }

    override suspend fun release() = withContext(Dispatchers.Main) {
        configureFirebase()
        val messaging = FIRMessaging.messaging()
        messaging.setAutoInitEnabled(false)
        suspendCancellableCoroutine { done ->
            messaging.deleteTokenWithCompletion { error ->
                done.resumeWith(if (error == null) Result.success(Unit) else Result.failure(failure(error)))
            }
        }
    }

    override fun randomKey() = ByteArray(32).also { key ->
        key.usePinned { check(SecRandomCopyBytes(kSecRandomDefault, key.size.toULong(), it.addressOf(0)) == errSecSuccess) }
    }

    override fun read(): String? = runCatching { keychain.getStringOrNull(LINKS_KEY) }.onFailure { logError("keychain read failed", it) }.getOrNull()

    override fun write(links: String?) {
        runCatching { if (links == null) keychain.remove(LINKS_KEY) else keychain.putString(LINKS_KEY, links) }.onFailure { logError("keychain write failed", it) }
    }
}

private fun failure(error: NSError?) = IllegalStateException(error?.localizedDescription ?: "Firebase")

/** Called by the app delegate once Apple answered. */
@Suppress("unused") // Called from Swift.
fun pushRegistered(address: NSData) {
    ApplePush.pending?.complete(address)
}

@Suppress("unused") // Called from Swift.
fun pushRefused(error: NSError) {
    ApplePush.pending?.completeExceptionally(failure(error))
}

/** A notification was tapped: the app opens on the house it comes from. */
@Suppress("unused") // Called from Swift.
fun pushTapped(reference: String) {
    KoinPlatform.getKoin().get<PushLinks>().byReference(reference)?.let { PushOpened.open(it.server) }
}
