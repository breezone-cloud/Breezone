package com.breezone.app.data

import com.russhwolf.settings.ExperimentalSettingsApi
import com.russhwolf.settings.ExperimentalSettingsImplementation
import com.russhwolf.settings.KeychainSettings
import kotlinx.cinterop.addressOf
import kotlinx.cinterop.usePinned
import platform.Foundation.CFBridgingRetain
import platform.Security.kSecAttrAccessible
import platform.Security.kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
import platform.Security.kSecAttrService
import platform.UIKit.UIDevice

/**
 * Values are stored in the iOS Keychain, readable while the phone is locked (once unlocked since it
 * started): iOS starts the app in the background when the phone leaves the home. Keychain failures
 * (e.g. an unsigned build without the keychain entitlement) never crash the app: the session is
 * simply not kept, and the user is asked for the password again.
 */
@OptIn(ExperimentalSettingsImplementation::class, ExperimentalSettingsApi::class, kotlinx.cinterop.ExperimentalForeignApi::class)
actual class SecureStore : KeyValues {
    private val keychain = KeychainSettings(
        kSecAttrService to CFBridgingRetain("com.breezone.app.session"),
        kSecAttrAccessible to kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly,
    )

    /** Up to 0.20.0-beta.7, only readable while unlocked: each value moves when it is read. */
    private val before = KeychainSettings(service = "com.breezone.app")

    /** False until the phone is unlocked once since it started. */
    val readable: Boolean get() = runCatching { keychain.getStringOrNull(PHONE_ID_KEY) }.isSuccess

    actual override fun get(key: String): String? = runCatching { keychain.getStringOrNull(key) ?: moved(key) }
        .onFailure { println("Breezone: keychain read failed: ${it.message}") }
        .getOrNull()

    private fun moved(key: String): String? = before.getStringOrNull(key)?.also {
        keychain.putString(key, it)
        before.remove(key)
    }

    actual override fun set(key: String, value: String) {
        runCatching {
            keychain.putString(key, value)
            before.remove(key)
        }.onFailure { println("Breezone: keychain write failed: ${it.message}") }
    }

    actual override fun remove(key: String) {
        val _ = runCatching { keychain.remove(key) }
        val _ = runCatching { before.remove(key) }
    }
}

actual val STORE_URLS = listOf("itms-apps://apps.apple.com/app/id6837482814", "https://apps.apple.com/app/id6837482814")

actual fun deviceName(): String = "${UIDevice.currentDevice.name} (iOS)"

private const val PHONE_ID_KEY = "phone_id"

/** Kept in the Keychain, which outlives the app: iOS changes its own identifier at each installation. */
@OptIn(kotlin.uuid.ExperimentalUuidApi::class)
actual fun phoneId(): String? {
    val store = SecureStore()
    if (store.get(PHONE_ID_KEY) == null) store.set(PHONE_ID_KEY, kotlin.uuid.Uuid.random().toString())
    return store.get(PHONE_ID_KEY)
}

/** iOS asks for the local network itself (NSLocalNetworkUsageDescription) and cannot be checked. */
actual fun localNetworkBlocked(): Boolean = false

@OptIn(kotlinx.cinterop.ExperimentalForeignApi::class)
actual fun sha256(bytes: ByteArray): ByteArray {
    val out = UByteArray(platform.CoreCrypto.CC_SHA256_DIGEST_LENGTH)
    out.usePinned { o ->
        if (bytes.isEmpty()) {
            platform.CoreCrypto.CC_SHA256(null, 0u, o.addressOf(0))
        } else {
            bytes.usePinned { b -> platform.CoreCrypto.CC_SHA256(b.addressOf(0), bytes.size.toUInt(), o.addressOf(0)) }
        }
    }
    return out.toByteArray()
}

actual fun logError(what: String, error: Throwable) {
    println("Breezone: $what: ${error::class.simpleName}: ${error.message}")
}

actual fun cacheDirectory(): String? =
    platform.Foundation.NSSearchPathForDirectoriesInDomains(platform.Foundation.NSCachesDirectory, platform.Foundation.NSUserDomainMask, true).firstOrNull() as? String

actual val shadowsWork = platform.Foundation.NSProcessInfo.processInfo.environment["SIMULATOR_UDID"] == null
