package com.crossdesk.android.host

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.crossdesk_ffi.FfiFrame

class FrameQueueTest {
    private var requests = 0
    private val queue = FrameQueue(size = 2) { requests++ }

    private fun add(
        number: Int,
        keyframe: Boolean = false,
    ) = queue.add(FfiFrame(ByteArray(0), keyframe, 1080u, 2400u, number.toULong()))

    private fun takeAll() = generateSequence { queue.next(patienceMs = 0) }.map { it.timestampUs.toInt() }.toList()

    @Test
    fun framesComeOutInOrder() {
        add(1, keyframe = true)
        add(2)
        assertEquals(listOf(1, 2), takeAll())
        assertEquals(0, requests)
    }

    @Test
    fun afterALostFrameNothingComesBeforeTheNextKeyframe() {
        add(1, keyframe = true)
        add(2)
        add(3)
        add(4)
        assertEquals(emptyList<Int>(), takeAll())
        assertEquals(1, requests)

        add(5, keyframe = true)
        add(6)
        assertEquals(listOf(5, 6), takeAll())
        assertEquals(1, requests)
    }

    @Test
    fun aKeyframeReplacesWhatIsStillWaiting() {
        add(1, keyframe = true)
        add(2)
        add(3, keyframe = true)
        assertEquals(listOf(3), takeAll())
        assertEquals(0, requests)
    }

    @Test
    fun aNewStartForgetsALoss() {
        add(1)
        add(2)
        add(3)
        queue.clear()
        add(4)
        assertEquals(listOf(4), takeAll())
    }
}
