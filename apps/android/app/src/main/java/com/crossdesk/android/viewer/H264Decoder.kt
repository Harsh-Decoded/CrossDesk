package com.crossdesk.android.viewer

import android.media.MediaCodec
import android.media.MediaFormat
import android.os.Build
import android.view.Surface
import uniffi.crossdesk_ffi.FfiFrame

/** Decodes H.264 Annex-B frames straight onto a Surface with the hardware decoder. */
class H264Decoder(
    private val surface: Surface,
    private val onNeedKeyframe: () -> Unit,
) {
    private var codec: MediaCodec? = null
    private var width = 0
    private var height = 0
    private var waitingForKeyframe = true

    @Synchronized
    fun decode(frame: FfiFrame) {
        val frameWidth = frame.width.toInt()
        val frameHeight = frame.height.toInt()
        if (frame.keyframe && sizeChanged(frameWidth, frameHeight)) {
            restart(frameWidth, frameHeight)
        }
        val decoder = codec
        if (decoder == null || (waitingForKeyframe && !frame.keyframe)) return
        queue(decoder, frame)
    }

    private fun queue(
        decoder: MediaCodec,
        frame: FfiFrame,
    ) {
        val index = decoder.dequeueInputBuffer(INPUT_TIMEOUT_US)
        if (index < 0) {
            // Dropping a frame breaks the picture until the next keyframe.
            waitingForKeyframe = true
            onNeedKeyframe()
            return
        }
        waitingForKeyframe = false
        val buffer = decoder.getInputBuffer(index) ?: return
        buffer.clear()
        buffer.put(frame.data)
        val flags = if (frame.keyframe) MediaCodec.BUFFER_FLAG_KEY_FRAME else 0
        decoder.queueInputBuffer(index, 0, frame.data.size, frame.timestampUs.toLong(), flags)
        render(decoder)
    }

    private fun sizeChanged(
        newWidth: Int,
        newHeight: Int,
    ): Boolean = codec == null || newWidth != width || newHeight != height

    private fun render(decoder: MediaCodec) {
        val info = MediaCodec.BufferInfo()
        while (true) {
            val index = decoder.dequeueOutputBuffer(info, 0)
            if (index < 0) return
            decoder.releaseOutputBuffer(index, true)
        }
    }

    private fun restart(
        newWidth: Int,
        newHeight: Int,
    ) {
        release()
        val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, newWidth, newHeight)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            format.setInteger(MediaFormat.KEY_LOW_LATENCY, 1)
        }
        codec =
            MediaCodec.createDecoderByType(MediaFormat.MIMETYPE_VIDEO_AVC).apply {
                configure(format, surface, null, 0)
                start()
            }
        width = newWidth
        height = newHeight
        waitingForKeyframe = true
    }

    @Synchronized
    fun release() {
        codec?.run {
            runCatching { stop() }
            release()
        }
        codec = null
    }

    private companion object {
        const val INPUT_TIMEOUT_US = 10_000L
    }
}
