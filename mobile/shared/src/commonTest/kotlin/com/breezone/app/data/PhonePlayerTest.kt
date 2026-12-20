package com.breezone.app.data

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import kotlin.random.Random
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class PhoneSpeakerTest {
    private val a = PhoneSong("/media/a.mp3", "A")
    private val b = PhoneSong("/media/b.mp3", "B")
    private val c = PhoneSong("/media/c.mp3", "C")
    private val none = JsonObject(emptyMap())

    @Test
    fun aSongDroppedPlaysAlone() {
        val change = editQueue(listOf(a, b), 2, "play_url", buildJsonObject { put("url", "/media/d.mp3"); put("title", "D"); put("artist", "X") }, true)!!
        assertEquals(listOf(PhoneSong("/media/d.mp3", "D", "X")), change.queue)
        assertEquals(1, change.start)
    }

    @Test
    fun queuedSongsWaitWhileOnePlays() {
        val params = buildJsonObject { put("url", "/media/c.mp3") }
        assertNull(editQueue(listOf(a), 1, "queue_url", params, true)!!.start)
        assertEquals(2, editQueue(listOf(a), 1, "queue_url", params, false)!!.start)
        val inserted = editQueue(listOf(a, b), 2, "insert_url", buildJsonObject { put("url", "/media/c.mp3"); put("position", 1) }, true)!!
        assertEquals(listOf("c.mp3", "A", "B"), inserted.queue.map { it.title })
        assertEquals(3, inserted.track, "the song playing keeps playing")
    }

    @Test
    fun theQueueIsEditedAroundTheSongPlaying() {
        assertEquals(2, editQueue(listOf(a, b, c), 3, "remove_track", buildJsonObject { put("track", 1) }, true)!!.track)
        assertTrue(editQueue(listOf(a, b, c), 1, "remove_track", buildJsonObject { put("track", 1) }, true)!!.stop)
        val moved = editQueue(listOf(a, b, c), 2, "move_track", buildJsonObject { put("track", 1); put("to", 3) }, true)!!
        assertEquals(listOf(b, c, a), moved.queue)
        assertEquals(1, moved.track)
        assertNull(editQueue(listOf(a), 1, "play_track", buildJsonObject { put("track", 4) }, true))
        assertNull(editQueue(listOf(a), 1, "dance", none, true))
    }

    @Test
    fun whatPlaysNext() {
        assertEquals(2, nextTrack(3, 1, shuffle = false, repeat = "off"))
        assertNull(nextTrack(3, 3, shuffle = false, repeat = "off"))
        assertEquals(1, nextTrack(3, 3, shuffle = false, repeat = "all"))
        repeat(20) { assertTrue(nextTrack(3, 2, shuffle = true, repeat = "off", random = Random(it)) in setOf(1, 3)) }
        assertNull(nextTrack(0, null, shuffle = true, repeat = "all"))
    }
}
