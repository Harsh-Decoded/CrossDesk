package com.crossdesk.android.host

import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import uniffi.crossdesk_ffi.FfiFrame
import uniffi.crossdesk_ffi.FfiMonitor
import uniffi.crossdesk_ffi.FrameSource
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/** The phone screen, size already scaled for streaming. */
data class ScreenSize(
    val width: Int,
    val height: Int,
    val densityDpi: Int,
)

/**
 * Captures the screen with MediaProjection and encodes it with the hardware H.264
 * encoder. One VirtualDisplay per projection (an Android 14 rule); a new encoder
 * surface is swapped in when quality changes.
 */
class ScreenEncoder(
    private val projection: MediaProjection,
    private val size: ScreenSize,
) : FrameSource {
    private val frames = LinkedBlockingQueue<FfiFrame>(QUEUE_SIZE)
    private val thread = HandlerThread("crossdesk-encoder").apply { start() }
    private val handler = Handler(thread.looper)
    private var codec: MediaCodec? = null
    private var display: VirtualDisplay? = null
    private var config = ByteArray(0)
    private var frameIntervalMs = DEFAULT_INTERVAL_MS

    /** True while a session is streaming; one projection can feed one session. */
    @Volatile var inUse = false
        private set

    override fun monitors(): List<FfiMonitor> =
        listOf(FfiMonitor(0u, "Phone screen", size.width.toUInt(), size.height.toUInt(), true))

    @Synchronized
    override fun start(
        monitorId: UInt,
        maxFps: UInt,
        bitrateKbps: UInt,
    ) {
        frameIntervalMs = MILLIS_PER_SECOND / maxFps.toLong().coerceAtLeast(1)
        inUse = true
        val next = createEncoder(maxFps.toInt(), bitrateKbps.toInt())
        val surface = next.createInputSurface()
        next.start()
        val existing = display
        if (existing == null) {
            display =
                projection.createVirtualDisplay(
                    "CrossDesk",
                    size.width,
                    size.height,
                    size.densityDpi,
                    DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                    surface,
                    null,
                    handler,
                )
        } else {
            existing.surface = surface
        }
        releaseCodec()
        codec = next
    }

    private fun createEncoder(
        fps: Int,
        bitrateKbps: Int,
    ): MediaCodec {
        val format =
            MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, size.width, size.height).apply {
                setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
                setInteger(MediaFormat.KEY_BIT_RATE, bitrateKbps * BITS_PER_KILOBIT)
                setInteger(MediaFormat.KEY_FRAME_RATE, fps)
                setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, KEYFRAME_INTERVAL_SECONDS)
                // Keeps frames coming while the screen is still, so new viewers get a picture.
                setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, REPEAT_AFTER_US)
            }
        val encoder = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        encoder.setCallback(Callback(), handler)
        encoder.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
        return encoder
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
            val buffer = codec.getOutputBuffer(index)
            if (buffer != null && info.size > 0) {
                val bytes = ByteArray(info.size)
                buffer.position(info.offset)
                buffer.get(bytes)
                if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) {
                    config = bytes
                } else {
                    val keyframe = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
                    // Viewers need SPS/PPS in front of every keyframe to start decoding.
                    val data = if (keyframe) config + bytes else bytes
                    enqueue(FfiFrame(data, keyframe, size.width.toUInt(), size.height.toUInt(), info.presentationTimeUs.toULong()))
                }
            }
            codec.releaseOutputBuffer(index, false)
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

    private fun enqueue(frame: FfiFrame) {
        if (!frames.offer(frame)) {
            frames.clear()
            frames.offer(frame)
            if (!frame.keyframe) requestKeyframe()
        }
    }

    override fun nextFrame(): FfiFrame? = frames.poll(frameIntervalMs, TimeUnit.MILLISECONDS)

    override fun requestKeyframe() {
        codec?.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) })
    }

    override fun updateSettings(
        maxFps: UInt,
        bitrateKbps: UInt,
    ) {
        frameIntervalMs = MILLIS_PER_SECOND / maxFps.toLong().coerceAtLeast(1)
        codec?.setParameters(
            Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_VIDEO_BITRATE, bitrateKbps.toInt() * BITS_PER_KILOBIT) },
        )
    }

    @Synchronized
    override fun stop() {
        // Keep the VirtualDisplay: Android 14 allows only one per projection.
        display?.surface = null
        releaseCodec()
        frames.clear()
        inUse = false
    }

    private fun releaseCodec() {
        codec?.run {
            runCatching { stop() }
            release()
        }
        codec = null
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
        const val KEYFRAME_INTERVAL_SECONDS = 2
        const val REPEAT_AFTER_US = 100_000L
        const val MILLIS_PER_SECOND = 1000L
        const val DEFAULT_INTERVAL_MS = 33L
    }
}
