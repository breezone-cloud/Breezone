package com.breezone.app.ui.components

import androidx.compose.runtime.Composable
import com.breezone.app.data.ThreadCredentials

/**
 * The phone's own screen for adding a new Matter device (Google Play Services on Android): it scans
 * the code, does the Bluetooth and puts the device on the network, then hands it to Breezone.
 */
interface MatterSetup {
    /** Gives the system the Thread network to put new devices on. The network key goes nowhere else. */
    suspend fun storeThreadNetwork(credentials: ThreadCredentials)

    /**
     * Shows the system's screen. [handOver] gets the passcode and the address of the device once it
     * is on the network and tells whether Breezone took it. True when the device was added.
     */
    suspend fun commission(handOver: suspend (passcode: Long, address: String) -> Boolean): Boolean
}

/** Null where the phone has no such screen (no Google Play Services, iOS for now). */
@Composable
expect fun rememberMatterSetup(): MatterSetup?

/** The bytes of a hexadecimal text (the server checked it). */
internal fun hexBytes(hex: String): ByteArray = ByteArray(hex.length / 2) { hex.substring(it * 2, it * 2 + 2).toInt(16).toByte() }
