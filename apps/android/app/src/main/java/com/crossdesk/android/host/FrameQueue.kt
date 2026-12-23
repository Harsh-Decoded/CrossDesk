package com.crossdesk.android.host

import uniffi.crossdesk_ffi.FfiFrame
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/**
 * Frames on their way from the encoder to the core.
 *
 * A frame is only useful after every frame since the last keyframe. So once one is lost, because the core was too
 * slow to take it, everything up to the next keyframe is left out. [onLoss] has to ask the encoder for that keyframe.
 */
class FrameQueue(
    size: Int,
    private val onLoss: () -> Unit,
) {
    private val frames = LinkedBlockingQueue<FfiFrame>(size)
    private var waitsForKeyframe = false

    @Synchronized
    fun add(frame: FfiFrame) {
        if (frame.keyframe) waitsForKeyframe = false
        if (waitsForKeyframe || frames.offer(frame)) return
        frames.clear()
        if (frame.keyframe) {
            frames.offer(frame)
        } else {
            waitsForKeyframe = true
            onLoss()
        }
    }

    /** Waits up to [patienceMs] for a frame. */
    fun next(patienceMs: Long): FfiFrame? = frames.poll(patienceMs, TimeUnit.MILLISECONDS)

    @Synchronized
    fun clear() {
        frames.clear()
        waitsForKeyframe = false
    }
}
