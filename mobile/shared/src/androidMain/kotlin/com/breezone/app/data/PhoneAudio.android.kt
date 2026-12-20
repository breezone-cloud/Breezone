package com.breezone.app.data

import android.content.Context
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import org.koin.core.context.GlobalContext

actual class PhoneAudio actual constructor() {
    actual var onEnded: () -> Unit = {}
    actual var onFailed: () -> Unit = {}

    private val player: ExoPlayer = ExoPlayer.Builder(GlobalContext.get().get<Context>())
        .setAudioAttributes(AudioAttributes.Builder().setUsage(C.USAGE_MEDIA).setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).build(), true)
        .setHandleAudioBecomingNoisy(true)
        .build()
        .apply {
            addListener(object : Player.Listener {
                override fun onPlaybackStateChanged(state: Int) {
                    if (state == Player.STATE_ENDED) onEnded()
                }

                override fun onPlayerError(error: PlaybackException) = onFailed()
            })
        }

    actual fun play(url: String) {
        player.setMediaItem(MediaItem.fromUri(url))
        player.prepare()
        player.playWhenReady = true
    }

    actual fun resume() {
        player.playWhenReady = true
    }

    actual fun pause() {
        player.playWhenReady = false
    }

    actual fun stop() {
        player.stop()
        player.clearMediaItems()
    }

    actual fun seek(seconds: Double) = player.seekTo((seconds * 1000).toLong())

    actual fun volume(level: Float) {
        player.volume = level.coerceIn(0f, 1f)
    }

    actual val position: Double? get() = if (loaded) player.currentPosition / 1000.0 else null
    actual val duration: Double? get() = player.duration.takeIf { it != C.TIME_UNSET && it > 0 }?.let { it / 1000.0 }
    actual val loaded: Boolean get() = player.mediaItemCount > 0 && player.playbackState != Player.STATE_IDLE
}
