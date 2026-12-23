package com.crossdesk.android.viewer

import android.media.MediaCodec
import android.media.MediaFormat
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.view.Surface
import com.crossdesk.android.core.unlessStopped
import uniffi.crossdesk_ffi.FfiFrame

/**
 * Decodes H.264 Annex-B frames straight onto a Surface with the hardware decoder.
 *
 * Runs MediaCodec in callback mode: every decoded picture is drawn as soon as it is ready.
 * A computer sends nothing while its screen is still, so a decoder that only drains its
 * output when the next frame arrives would keep the last picture (or the first) hidden.
 */
class H264Decoder(
    private val surface: Surface,
    private val onNeedKeyframe: () -> Unit,
) {
    private val thread = HandlerThread("crossdesk-decoder").apply { start() }
    private val handler = Handler(thread.looper)
    private val waiting = ArrayDeque<FfiFrame>()
    private val freeInputs = ArrayDeque<Int>()
    private var codec: MediaCodec? = null
    private var width = 0
    private var height = 0
    private var waitingForKeyframe = true
    private var isReleased = false

    /** Never throws: the core calls it. A decoder that fails starts again with the next keyframe. */
    @Synchronized
    fun decode(frame: FfiFrame) {
        if (isReleased) return
        runCatching { accept(frame) }.onFailure { startAgain() }
    }

    private fun accept(frame: FfiFrame) {
        if (frame.keyframe && sizeChanged(frame)) restart(frame.width.toInt(), frame.height.toInt())
        if (codec == null || (waitingForKeyframe && !frame.keyframe)) return
        waitingForKeyframe = false
        if (waiting.size >= MAX_WAITING) {
            // The decoder fell behind. Skipping frames breaks the picture until a keyframe.
            waiting.clear()
            waitingForKeyframe = !frame.keyframe
            onNeedKeyframe()
            if (waitingForKeyframe) return
        }
        waiting.addLast(frame)
        feed()
    }

    private fun sizeChanged(frame: FfiFrame): Boolean = codec == null || frame.width.toInt() != width || frame.height.toInt() != height

    @Synchronized
    private fun onInputAvailable(
        source: MediaCodec,
        index: Int,
    ) {
        if (source !== codec) return
        freeInputs.addLast(index)
        runCatching { feed() }.onFailure { startAgain() }
    }

    @Synchronized
    private fun onFailed(source: MediaCodec) {
        if (source === codec) startAgain()
    }

    private fun startAgain() {
        stopCodec()
        waitingForKeyframe = true
        onNeedKeyframe()
    }

    private fun feed() {
        val decoder = codec ?: return
        while (waiting.isNotEmpty() && freeInputs.isNotEmpty()) {
            val frame = waiting.removeFirst()
            val index = freeInputs.removeFirst()
            val buffer = decoder.getInputBuffer(index) ?: continue
            buffer.clear()
            buffer.put(frame.data)
            val flags = if (frame.keyframe) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0
            decoder.queueInputBuffer(index, 0, frame.data.size, frame.timestampUs.toLong(), flags)
        }
    }

    private fun restart(
        newWidth: Int,
        newHeight: Int,
    ) {
        stopCodec()
        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, newWidth, newHeight)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            format.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        }
        val decoder = MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
        // Kept before it is set up: if that fails, it still has to be released.
        codec = decoder
        decoder.setCallback(Callbacks(), handler)
        decoder.configure(format, surface, null, 0)
        decoder.start()
        width = newWidth
        height = newHeight
        waitingForKeyframe = true
    }

    private fun stopCodec() {
        codec?.run {
            unlessStopped { stop() }
            release()
        }
        codec = null
        waiting.clear()
        freeInputs.clear()
    }

    @Synchronized
    fun release() {
        isReleased = true
        stopCodec()
        thread.quitSafely()
    }

    private inner class Callbacks : MediaCodec.Callback() {
        override fun onInputBufferAvailable(
            codec: MediaCodec,
            index: Int,
        ) = onInputAvailable(codec, index)

        override fun onOutputBufferAvailable(
            codec: MediaCodec,
            index: Int,
            info: MediaCodec.BufferInfo,
        ) {
            // Draws the picture now. Fails harmlessly if the codec was just released.
            unlessStopped { codec.releaseOutputBuffer(index, true) }
        }

        override fun onError(
            codec: MediaCodec,
            error: MediaCodec.CodecException,
        ) = onFailed(codec)

        override fun onOutputFormatChanged(
            codec: MediaCodec,
            format: MediaFormat,
        ) = Unit
    }

    private companion object {
        const val MAX_WAITING = 8
    }
}
