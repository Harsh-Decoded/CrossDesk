package com.crossdesk.android.viewer

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.media.AudioAttributes
import android.media.AudioDeviceCallback
import android.media.AudioDeviceInfo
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
    context: Context,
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
    private val pulledOut =
        object : BroadcastReceiver() {
            override fun onReceive(
                context: Context,
                intent: Intent,
            ) = silence()
        }

    /** Between [start] and [stop]. */
    @Volatile
    private var hasStarted = false

    /**
     * The same while nothing plays, because Android may not send the news for [pulledOut] then. While something plays
     * that news is better: Android does not send it when the person changes from one pair of headphones to another.
     */
    private val outputs =
        object : AudioDeviceCallback() {
            override fun onAudioDevicesRemoved(gone: Array<AudioDeviceInfo>) {
                if (hasStarted) return
                val left = phone.getDevices(AudioManager.GET_DEVICES_OUTPUTS)
                // A microphone can have the same type.
                val goneOutputs = gone.filter { it.isSink }
                if (Headphones.areGone(goneOutputs.map { it.type }, left.map { it.type })) silence()
            }
        }

    private var track: AudioTrack? = null

    init {
        val news = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
        ContextCompat.registerReceiver(context, pulledOut, news, ContextCompat.RECEIVER_NOT_EXPORTED)
        phone.registerAudioDeviceCallback(outputs, Handler(Looper.getMainLooper()))
    }

    /** The core calls everything from here to [stop] on one thread. */
    override fun start() {
        Process.setThreadPriority(Process.THREAD_PRIORITY_AUDIO)
        runCatching { begin() }.onFailure { error ->
            throw PhoneException.Failed(error.message ?: "Android does not let the app play now.")
        }
    }

    private fun begin() {
        turn.take { phone.requestAudioFocus(request) }
        hasStarted = true
        track = newTrack().apply { play() }
    }

    /**
     * What waits here comes late. This is the smallest size that also works on a phone that refuses the fast way.
     * Where Android allows it, `setBufferSizeInFrames` could make it smaller still.
     */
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
        hasStarted = false
        Process.setThreadPriority(Process.THREAD_PRIORITY_DEFAULT)
    }

    private fun silence() {
        _silenced.trySend(Unit)
    }
}
