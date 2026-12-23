package com.crossdesk.android.viewer

import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FfiMouseButton
import kotlin.math.abs

/** How far fingers move for one step of the mouse wheel. */
private const val SCROLL_STEP_PX = 40f

/** The mouse of the other device. */
class RemoteMouse(
    private val send: (FfiInputEvent) -> Unit,
) {
    var isLeftHeld = false
        private set
    private var scrolled = 0f

    /** [to] is 0..1 of the other screen. */
    fun move(to: ViewPoint) = send(FfiInputEvent.Pointer(to.x, to.y))

    fun click(button: FfiMouseButton) {
        send(FfiInputEvent.Button(button, true))
        send(FfiInputEvent.Button(button, false))
    }

    fun pressLeft() {
        if (isLeftHeld) return
        isLeftHeld = true
        send(FfiInputEvent.Button(FfiMouseButton.LEFT, true))
    }

    fun releaseLeft() {
        if (!isLeftHeld) return
        isLeftHeld = false
        send(FfiInputEvent.Button(FfiMouseButton.LEFT, false))
    }

    /** Fingers moving up scroll the page down, like on a touchpad. */
    fun scroll(dy: Float) {
        scrolled += dy
        while (abs(scrolled) >= SCROLL_STEP_PX) {
            val down = scrolled < 0
            send(FfiInputEvent.Wheel(0, if (down) 1 else -1))
            scrolled += if (down) SCROLL_STEP_PX else -SCROLL_STEP_PX
        }
    }
}
