package com.crossdesk.android.host

import android.annotation.SuppressLint
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioPlaybackCaptureConfiguration
import android.media.AudioRecord
import android.media.projection.MediaProjection
import android.os.Process
import com.crossdesk.android.core.SoundFormat
import uniffi.crossdesk_ffi.PhoneException
import uniffi.crossdesk_ffi.SoundSource
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.TimeSource

/**
 * Records what the other apps on this phone play, as long as the screen is shared. Never the microphone, although
 * Android's permission has its name. An app can refuse to be recorded, and Android leaves out calls and ringtones.
 */
class SoundRecorder(
    private val projection: MediaProjection,
) : SoundSource {
    private val bytes = ByteArray(SoundFormat.bytesFor(AT_ONCE_MS))
    private var record: AudioRecord? = null
    private var isClosed = false

    /** The core calls everything from here to [stop] on one thread. */
    override fun start() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO)
        runCatching { record() }.onFailure { error ->
            throw PhoneException.Failed(error.message ?: "Android does not let the app record the sound.")
        }
    }

    // Without the permission it fails, and the core says that the sound cannot be recorded.
    @SuppressLint("MissingPermission")
    @Synchronized
    private fun record() {
        check(!isClosed) { "The screen is not shared any more." }
        val new =
            AudioRecord
                .Builder()
                .setAudioPlaybackCaptureConfig(whatIsPlayed())
                .setAudioFormat(SoundFormat.with(AudioFormat.CHANNEL_IN_STEREO))
                .build()
        record = new
        new.startRecording()
        check(new.recordingState == AudioRecord.RECORDSTATE_RECORDING) { "Android did not start recording the sound." }
    }

    /** Fails if Android shares the screen without its sound. */
    private fun whatIsPlayed() =
        AudioPlaybackCaptureConfiguration
            .Builder(projection)
            .addMatchingUsage(AudioAttributes.USAGE_MEDIA)
            .addMatchingUsage(AudioAttributes.USAGE_GAME)
            .addMatchingUsage(AudioAttributes.USAGE_UNKNOWN)
            // While this phone is at another device, its sound must not go round in a circle.
            .excludeUid(Process.myUid())
            .build()

    /** Not a read that waits: without sound it could wait for ever, and nobody could stop it. */
    override fun nextSound(): ByteArray {
        val since = TimeSource.Monotonic.markNow()
        while (since.elapsedNow() < PATIENCE) {
            val count = read()
            if (count > 0) return bytes.copyOf(count)
            Thread.sleep(A_MOMENT_MS)
        }
        return ByteArray(0)
    }

    @Synchronized
    private fun read(): Int {
        val count = record?.read(bytes, 0, bytes.size, AudioRecord.READ_NON_BLOCKING) ?: AudioRecord.ERROR
        if (count < 0) throw PhoneException.Failed("Android stopped recording the sound ($count).")
        return count
    }

    override fun stop() {
        release()
        Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT)
    }

    /** The screen is not shared any more. */
    @Synchronized
    fun close() {
        isClosed = true
        release()
    }

    @Synchronized
    private fun release() {
        record?.release()
        record = null
    }

    private companion object {
        val PATIENCE = 50.milliseconds
        const val A_MOMENT_MS = 5L

        /** What may have come since the last call, if the phone was busy. */
        const val AT_ONCE_MS = 40
    }
}
