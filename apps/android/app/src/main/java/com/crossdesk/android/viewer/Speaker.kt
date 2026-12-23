package com.crossdesk.android.viewer

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioFormat
import android.media.AudioManager
import android.media.AudioTrack
import android.os.Handler
import android.os.Looper
import android.os.Process
import androidx.core.content.ContextCompat
import com.crossdesk.android.core.SoundFormat
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.receiveAsFlow
import uniffi.crossdesk_ffi.PhoneException
import uniffi.crossdesk_ffi.SoundOutput

/** Plays the sound of the other device like a video app does: with the volume keys, and one app at a time. */
class Speaker(
    private val context: Context,
) : SoundOutput {
    private val _silenced = Channel<Unit>(Channel.CONFLATED)

    /** Each time, the sound has to go off until the person switches it on again. */
    val silenced: Flow<Unit> = _silenced.receiveAsFlow()

    private val phone = context.getSystemService(AudioManager::class.java)
    private val turn = LoudspeakerTurn(onLost = ::silence)
    private val likeAVideo = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build()
    private val request =
        AudioFocusRequest
            .Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(likeAVideo)
            .setAcceptsDelayedFocusGain(true)
            .setOnAudioFocusChangeListener(turn::changed, Handler(Looper.getMainLooper()))
            .build()

    /** The headphones were pulled out. What only one person heard must not come out of the loudspeaker. */
    private val headphones =
        object : BroadcastReceiver() {
            override fun onReceive(
                context: Context,
                intent: Intent,
            ) = silence()
        }

    private var isWatchingHeadphones = false
    private var track: AudioTrack? = null

    /** The core calls everything from here to [stop] on one thread. */
    override fun start() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO)
        runCatching { begin() }.onFailure { error ->
            throw PhoneException.Failed(error.message ?: "Android does not let the app play now.")
        }
    }

    private fun begin() {
        val pulledOut = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
        ContextCompat.registerReceiver(context, headphones, pulledOut, ContextCompat.RECEIVER_NOT_EXPORTED)
        isWatchingHeadphones = true
        turn.take { phone.requestAudioFocus(request) }
        track = newTrack().apply { play() }
    }

    /** As small as Android allows: what waits here comes late. */
    private fun newTrack(): AudioTrack {
        val channels = AudioFormat.CHANNEL_OUT_STEREO
        return AudioTrack
            .Builder()
            .setAudioAttributes(likeAVideo)
            .setAudioFormat(SoundFormat.with(channels))
            .setBufferSizeInBytes(AudioTrack.getMinBufferSize(SoundFormat.RATE, channels, SoundFormat.ENCODING))
            .setPerformanceMode(AudioTrack.PERFORMANCE_MODE_LOW_LATENCY)
            .build()
    }

    override fun play(sound: ByteArray): Boolean {
        if (!turn.isOurs) return false
        val written = track?.write(sound, 0, sound.size) ?: AudioTrack.ERROR
        if (written < 0) throw PhoneException.Failed("Android stopped playing the sound ($written).")
        return true
    }

    /** Comes also after a [start] that got stuck halfway. */
    override fun stop() {
        track?.release()
        track = null
        phone.abandonAudioFocusRequest(request)
        if (isWatchingHeadphones) context.unregisterReceiver(headphones)
        isWatchingHeadphones = false
        Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT)
    }

    private fun silence() {
        _silenced.trySend(Unit)
    }
}
