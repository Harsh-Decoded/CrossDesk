package com.crossdesk.android.host

import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.view.Surface
import com.crossdesk.android.core.unlessStopped
import uniffi.crossdesk_ffi.FfiFrame
import uniffi.crossdesk_ffi.FfiMonitor
import uniffi.crossdesk_ffi.FrameSource
import uniffi.crossdesk_ffi.PhoneException
import java.nio.ByteBuffer

/**
 * Encodes the screen with the hardware H.264 encoder. The [display] mirrors it and stays as long as the screen
 * is shared. While nobody watches it has no surface, so nothing is drawn. Whoever comes first starts an encoder.
 */
class ScreenEncoder(
    private var display: VirtualDisplay?,
    private val size: ScreenSize,
) : FrameSource {
    private val frames = FrameQueue(QUEUE_SIZE, onLoss = ::requestKeyframe)
    private val thread = HandlerThread("crossdesk-encoder").apply { start() }
    private val handler = Handler(thread.looper)

    @Volatile private var codec: MediaCodec? = null
    private var input: Surface? = null
    private var config = ByteArray(0)
    private var frameIntervalMs = DEFAULT_INTERVAL_MS

    override fun monitors(): List<FfiMonitor> = listOf(FfiMonitor(0u, "Phone screen", size.width.toUInt(), size.height.toUInt(), true))

    @Synchronized
    override fun start(
        monitorId: UInt,
        maxFps: UInt,
        bitrateKbps: UInt,
    ) {
        frameIntervalMs = MILLIS_PER_SECOND / maxFps.toLong().coerceAtLeast(1)
        releaseCodec()
        runCatching { capture(maxFps.toInt(), bitrateKbps.toInt()) }.onFailure { error ->
            releaseCodec()
            throw PhoneException.Failed(error.message ?: "The screen cannot be captured.")
        }
    }

    private fun capture(
        fps: Int,
        bitrateKbps: Int,
    ) {
        val encoder = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        codec = encoder
        encoder.setCallback(Callback(), handler)
        encoder.configure(videoFormat(fps, bitrateKbps), null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        val surface = encoder.createInputSurface()
        input = surface
        encoder.start()
        checkNotNull(display) { "The screen is not shared any more." }.surface = surface
    }

    private fun videoFormat(
        fps: Int,
        bitrateKbps: Int,
    ) = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, size.width, size.height).apply {
        setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
        setInteger(MediaFormat.KEY_BIT_RATE, bitrateKbps * BITS_PER_KILOBIT)
        setInteger(MediaFormat.KEY_FRAME_RATE, fps)
        // The encoder shares out the data for this many frames, but a phone draws up to 120 a second.
        setFloat(MediaFormat.KEY_MAX_FPS_TO_ENCODER, fps.toFloat())
        setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, KEYFRAME_INTERVAL_SECONDS)
        // Repeats the last picture for a moment. A screen that stays still sends nothing more (KI-32).
        setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, REPEAT_AFTER_US)
    }

    private inner class Callback : MediaCodec.Callback() {
        override fun onInputBufferAvailable(
            codec: MediaCodec,
            index: Int,
        ) = Unit

        override fun onOutputBufferAvailable(
            codec: MediaCodec,
            index: Int,
            info: MediaCodec.BufferInfo,
        ) {
            // The core can stop the codec in the middle of this, when the last person leaves.
            unlessStopped {
                codec.getOutputBuffer(index)?.let { read(it, info) }
                codec.releaseOutputBuffer(index, false)
            }
        }

        override fun onError(
            codec: MediaCodec,
            error: MediaCodec.CodecException,
        ) = Unit

        override fun onOutputFormatChanged(
            codec: MediaCodec,
            format: MediaFormat,
        ) = Unit
    }

    private fun read(
        buffer: ByteBuffer,
        info: MediaCodec.BufferInfo,
    ) {
        if (info.size == 0) return
        val bytes = ByteArray(info.size)
        buffer.position(info.offset)
        buffer.get(bytes)
        if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) {
            config = bytes
            return
        }
        val keyframe = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
        // Viewers need SPS/PPS in front of every keyframe to start decoding.
        val data = if (keyframe) config + bytes else bytes
        frames.add(FfiFrame(data, keyframe, size.width.toUInt(), size.height.toUInt(), info.presentationTimeUs.toULong()))
    }

    override fun nextFrame(): FfiFrame? = frames.next(frameIntervalMs)

    override fun requestKeyframe() = tellCodec(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0)

    override fun updateSettings(
        maxFps: UInt,
        bitrateKbps: UInt,
    ) {
        frameIntervalMs = MILLIS_PER_SECOND / maxFps.toLong().coerceAtLeast(1)
        tellCodec(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, bitrateKbps.toInt() * BITS_PER_KILOBIT)
    }

    /** Never throws: the core calls it, and the codec may have been stopped a moment ago. */
    private fun tellCodec(
        key: String,
        value: Int,
    ) {
        unlessStopped { codec?.setParameters(Bundle().apply { putInt(key, value) }) }
    }

    @Synchronized
    override fun stop() {
        unlessStopped { display?.surface = null }
        releaseCodec()
        frames.clear()
    }

    private fun releaseCodec() {
        codec?.run {
            unlessStopped { stop() }
            release()
        }
        codec = null
        input?.release()
        input = null
    }

    @Synchronized
    fun close() {
        stop()
        display?.release()
        display = null
        thread.quitSafely()
    }

    private companion object {
        const val QUEUE_SIZE = 4
        const val BITS_PER_KILOBIT = 1000

        // Whoever needs a keyframe asks for it. One that comes on its own only makes the picture softer for a
        // moment. This means never: some encoders do not start with the value for that, -1.
        const val KEYFRAME_INTERVAL_SECONDS = 3600
        const val REPEAT_AFTER_US = 100_000L
        const val MILLIS_PER_SECOND = 1000L
        const val DEFAULT_INTERVAL_MS = 33L
    }
}
