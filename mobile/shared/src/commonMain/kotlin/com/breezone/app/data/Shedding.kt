package com.breezone.app.data

import kotlinx.serialization.Serializable

/** A device of load shedding, in the order it gives way. */
@Serializable
data class ShedDevice(
    val deviceId: Long,
    val name: String = "",
    val roomId: Long? = null,
    /** "heater" | "relay" */
    val kind: String = "heater",
    /** "eco" | "frost" | "off" */
    val action: String? = null,
    /** "shed" | "window" | "ready" | "idle" | "offline" */
    val state: String = "idle",
    val power: Double? = null,
)

/** A device held by load shedding or an open window, and the mode set back when let go. */
@Serializable
data class ShedHold(val deviceId: Long, val reason: String = "shed", val chosen: String = "", val since: Long = 0)

@Serializable
data class ShedEvent(val at: Long, val kind: String = "", val deviceId: Long? = null, val roomId: Long? = null, val name: String = "", val mode: String? = null)

@Serializable
data class RoomWindow(val roomId: Long, val enabled: Boolean = true, val delayMinutes: Int = 1, val open: Boolean = false, val held: Boolean = false)

/** Load shedding and the open windows (`GET /api/shedding`). */
@Serializable
data class SheddingView(
    val enabled: Boolean = false,
    val threshold: Int = 90,
    val powerKva: Double? = null,
    val meter: Boolean = false,
    val grid: Double? = null,
    val devices: List<ShedDevice> = emptyList(),
    val holds: List<ShedHold> = emptyList(),
    val journal: List<ShedEvent> = emptyList(),
    val windows: List<RoomWindow> = emptyList(),
)
