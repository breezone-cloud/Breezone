package com.breezone.app.data

import kotlinx.cinterop.ExperimentalForeignApi
import platform.AVFAudio.AVAudioSession
import platform.AVFAudio.AVAudioSessionCategoryPlayback
import platform.AVFAudio.setActive
import platform.AVFoundation.AVPlayer
import platform.AVFoundation.AVPlayerItem
import platform.AVFoundation.AVPlayerItemDidPlayToEndTimeNotification
import platform.AVFoundation.AVPlayerItemFailedToPlayToEndTimeNotification
import platform.AVFoundation.AVPlayerItemStatusFailed
import platform.AVFoundation.currentItem
import platform.AVFoundation.currentTime
import platform.AVFoundation.duration
import platform.AVFoundation.pause
import platform.AVFoundation.play
import platform.AVFoundation.replaceCurrentItemWithPlayerItem
import platform.AVFoundation.seekToTime
import platform.AVFoundation.volume
import platform.CoreMedia.CMTimeGetSeconds
import platform.CoreMedia.CMTimeMakeWithSeconds
import platform.Foundation.NSNotificationCenter
import platform.Foundation.NSOperationQueue
import platform.Foundation.NSURL
import platform.darwin.NSObjectProtocol

@OptIn(ExperimentalForeignApi::class)
actual class PhoneAudio actual constructor() {
    actual var onEnded: () -> Unit = {}
    actual var onFailed: () -> Unit = {}

    private val player = AVPlayer()
    private val observers = mutableListOf<NSObjectProtocol>()

    init {
        val session = AVAudioSession.sharedInstance()
        session.setCategory(AVAudioSessionCategoryPlayback, null)
        session.setActive(true, null)
        val center = NSNotificationCenter.defaultCenter
        observers += center.addObserverForName(AVPlayerItemDidPlayToEndTimeNotification, null, NSOperationQueue.mainQueue) { n ->
            if (n?.`object` == player.currentItem) onEnded()
        }
        observers += center.addObserverForName(AVPlayerItemFailedToPlayToEndTimeNotification, null, NSOperationQueue.mainQueue) { n ->
            if (n?.`object` == player.currentItem) onFailed()
        }
    }

    actual fun play(url: String) {
        val address = NSURL.URLWithString(url) ?: return onFailed()
        player.replaceCurrentItemWithPlayerItem(AVPlayerItem(uRL = address))
        player.play()
    }

    actual fun resume() = player.play()

    actual fun pause() = player.pause()

    actual fun stop() {
        player.pause()
        player.replaceCurrentItemWithPlayerItem(null)
    }

    actual fun seek(seconds: Double) = player.seekToTime(CMTimeMakeWithSeconds(seconds, 1000))

    actual fun volume(level: Float) {
        player.volume = level.coerceIn(0f, 1f)
    }

    actual val position: Double? get() = if (loaded) CMTimeGetSeconds(player.currentTime()).takeIf { !it.isNaN() } else null
    actual val duration: Double? get() = player.currentItem?.let { CMTimeGetSeconds(it.duration) }?.takeIf { !it.isNaN() && it > 0 }
    actual val loaded: Boolean get() = player.currentItem?.let { it.status != AVPlayerItemStatusFailed } ?: false
}
