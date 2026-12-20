package com.breezone.app.data

import com.breezone.app.resources.Res
import com.breezone.app.resources.ambiance_phone_model
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.put
import org.jetbrains.compose.resources.getString
import kotlin.math.min
import kotlin.math.roundToInt
import kotlin.random.Random

/** The sound of the phone: one title at a time. Every call is made on the main thread. */
expect class PhoneAudio() {
    fun play(url: String)
    fun resume()
    fun pause()
    fun stop()
    fun seek(seconds: Double)
    fun volume(level: Float)
    /** Seconds, while a title is loaded. */
    val position: Double?
    val duration: Double?
    val loaded: Boolean
    var onEnded: () -> Unit
    var onFailed: () -> Unit
}

data class PhoneSong(val url: String, val title: String, val artist: String? = null, val art: String? = null)

/** Where a command leaves the playlist, and the title to start (from 1), if any. */
data class PhoneChange(val queue: List<PhoneSong>, val track: Int?, val start: Int? = null, val stop: Boolean = false)

private fun JsonObject.str(key: String) = (this[key] as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotEmpty() }
private fun JsonObject.num(key: String) = (this[key] as? JsonPrimitive)?.doubleOrNull
private fun JsonObject.bool(key: String) = (this[key] as? JsonPrimitive)?.booleanOrNull

/** What a command does to the playlist (as the browser's speaker does). */
fun editQueue(queue: List<PhoneSong>, track: Int?, action: String, params: JsonObject, playing: Boolean): PhoneChange? {
    val n = { k: String -> params.num(k)?.roundToInt() ?: 0 }
    val song = {
        params.str("url")?.let { url -> PhoneSong(url, params.str("title") ?: url.substringAfterLast('/'), params.str("artist"), params.str("art")) }
    }
    return when (action) {
        "play_url" -> song()?.let { PhoneChange(listOf(it), 1, start = 1) }
        "queue_url" -> song()?.let { s ->
            val q = queue + s
            if (playing) PhoneChange(q, track) else PhoneChange(q, q.size, start = q.size)
        }
        "insert_url" -> song()?.let { s ->
            val at = n("position").coerceIn(1, queue.size + 1)
            val q = queue.toMutableList().apply { add(at - 1, s) }
            val t = if (track != null && track >= at) track + 1 else track
            if (playing) PhoneChange(q, t) else PhoneChange(q, at, start = at)
        }
        "play_track" -> n("track").takeIf { it in 1..queue.size }?.let { PhoneChange(queue, it, start = it) }
        "remove_track" -> {
            val t = n("track")
            if (t !in 1..queue.size) return null
            val q = queue.filterIndexed { i, _ -> i != t - 1 }
            if (track == t) PhoneChange(q, null, stop = true) else PhoneChange(q, if (track != null && track > t) track - 1 else track)
        }
        "move_track" -> {
            val t = n("track")
            val to = n("to")
            if (t !in 1..queue.size || to !in 1..queue.size) return null
            val q = queue.toMutableList()
            q.add(to - 1, q.removeAt(t - 1))
            val current = when {
                track == t -> to
                track == null -> null
                t < track && to >= track -> track - 1
                t > track && to <= track -> track + 1
                else -> track
            }
            PhoneChange(q, current)
        }
        "clear_queue" -> PhoneChange(emptyList(), null, stop = true)
        else -> null
    }
}

/** The title after `track`: another at random when shuffled, the first again when it repeats all. */
fun nextTrack(size: Int, track: Int?, shuffle: Boolean, repeat: String, random: Random = Random): Int? {
    if (size == 0) return null
    if (shuffle && size > 1) return (1..size).filter { it != track }.random(random)
    val after = (track ?: 0) + 1
    return when {
        after <= size -> after
        repeat == "all" -> 1
        else -> null
    }
}

/**
 * This phone as a speaker of a server: offered on its WebSocket, it plays what any screen, scenario
 * or automation tells it and tells back what it plays (`media.player`).
 */
class PhoneSpeaker(val api: BreezoneApi, val id: String, private val scope: CoroutineScope) {
    private var audio: PhoneAudio? = null
    private var queue: List<PhoneSong> = emptyList()
    private var track: Int? = null
    private var playing = false
    private var volume = 100
    private var muted = false
    private var bass = 0
    private var treble = 0
    private var shuffle = false
    private var repeat = "off"
    private var told = ""
    private val outgoing = Channel<JsonObject>(Channel.CONFLATED)
    private var job: Job? = null

    fun start() {
        if (job != null) return
        job = scope.launch(Dispatchers.Main) {
            launch {
                while (isActive) {
                    delay(1000)
                    tell(force = playing)
                }
            }
            var attempt = 0
            while (isActive) {
                val offer = buildJsonObject {
                    put("type", "player")
                    put("id", id)
                    put("name", deviceName())
                    put("streams", 1)
                }
                val _ = runCatching {
                    api.speaker(offer, outgoing) { m ->
                        attempt = 0
                        handle(m)
                    }
                }
                delay(min(30_000L, 1000L shl attempt.coerceAtMost(5)))
                attempt++
            }
        }
    }

    fun stop() {
        job?.cancel()
        job = null
        audio?.stop()
        playing = false
    }

    private fun sound(): PhoneAudio = audio ?: PhoneAudio().also { a ->
        a.onEnded = { ended() }
        a.onFailed = {
            playing = false
            tell()
        }
        a.volume(level())
        audio = a
    }

    private fun level() = if (muted) 0f else volume / 100f

    private suspend fun handle(m: JsonObject) {
        when (m.str("type")) {
            "hello" -> {
                told = ""
                tell()
            }
            "player_replaced" -> if (m.str("player") == id) {
                audio?.pause()
                playing = false
            }
            "player_act" -> if (m.str("player") == id) {
                val action = m.str("action") ?: return
                command(action, (m["params"] as? JsonObject) ?: JsonObject(emptyMap()))
                tell()
            }
        }
    }

    private fun startTrack(n: Int) {
        val song = queue.getOrNull(n - 1) ?: return
        track = n
        sound().play(api.mediaUrl(song.url))
        playing = true
    }

    private fun ended() {
        val again = if (repeat == "one") track else nextTrack(queue.size, track, shuffle, repeat)
        if (again != null) startTrack(again) else playing = false
        tell()
    }

    private fun command(action: String, params: JsonObject) {
        when (action) {
            "set" -> {
                params.num("volume")?.let { volume = it.roundToInt().coerceIn(0, 100) }
                params.bool("muted")?.let { muted = it }
                audio?.volume(level())
                when (params.bool("playing")) {
                    true -> when {
                        playing || queue.isEmpty() -> {}
                        track == null -> startTrack(1)
                        audio?.loaded != true -> startTrack(track!!)
                        else -> {
                            sound().resume()
                            playing = true
                        }
                    }
                    false -> {
                        audio?.pause()
                        playing = false
                    }
                    null -> {}
                }
                return
            }
            "previous" -> {
                val t = track ?: return
                if ((audio?.position ?: 0.0) > 3 || t == 1) audio?.seek(0.0) else startTrack(t - 1)
                return
            }
            "next" -> {
                nextTrack(queue.size, track, shuffle, repeat)?.let { startTrack(it) }
                return
            }
            "seek" -> {
                params.num("position")?.let { audio?.seek(it.coerceAtLeast(0.0)) }
                return
            }
            "tone" -> {
                params.num("bass")?.let { bass = it.roundToInt().coerceIn(-10, 10) }
                params.num("treble")?.let { treble = it.roundToInt().coerceIn(-10, 10) }
                return
            }
            "play_mode" -> {
                params.bool("shuffle")?.let { shuffle = it }
                params.str("repeat")?.takeIf { it in setOf("off", "all", "one") }?.let { repeat = it }
                return
            }
        }
        val change = editQueue(queue, track, action, params, playing) ?: return
        if (change.stop) {
            audio?.stop()
            playing = false
        }
        queue = change.queue
        track = change.track
        change.start?.let { startTrack(it) }
    }

    private fun tell(force: Boolean = false) {
        scope.launch(Dispatchers.Main) {
            val state = state()
            val text = state.toString()
            if (text == told && !force) return@launch
            told = text
            outgoing.trySend(buildJsonObject {
                put("type", "player_state")
                put("id", id)
                put("state", state)
            })
        }
    }

    private suspend fun state(): JsonObject {
        val song = track?.let { queue.getOrNull(it - 1) }
        val a = audio
        val at = a?.position?.takeIf { a.loaded }
        val of = a?.duration?.takeIf { a.loaded }
        return buildJsonObject {
            put("playing", playing)
            put("volume", volume)
            put("muted", muted)
            put("source", "music")
            put("model", getString(Res.string.ambiance_phone_model))
            song?.let {
                put("title", it.title)
                it.artist?.let { v -> put("artist", v) }
                it.art?.let { v -> put("art", v) }
                put("track_url", it.url)
            }
            put("queue", JsonArray(queue.map { JsonPrimitive(it.title) }))
            put("queue_kinds", JsonArray(queue.map { JsonPrimitive("audio") }))
            track?.let { put("track", it) }
            if (at != null && of != null) {
                put("track_position", at.toInt())
                put("track_duration", of.roundToInt())
                // Dated by the server, so that the position follows between two reports.
                put("track_position_ms", (at * 1000).roundToInt())
            }
            put("bass", bass)
            put("treble", treble)
            put("shuffle", shuffle)
            put("repeat", repeat)
        }
    }
}

/** The reference of a device, as its driver gives it. */
internal fun DeviceView.referenceText(): String? = (reference as? JsonPrimitive)?.contentOrNull

