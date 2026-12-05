package com.crossdesk.android.viewer

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FfiMouseButton
import kotlin.math.abs

/** What the session screen draws: the zoomed picture and the remote cursor. */
data class RemoteViewState(
    val mode: InputMode,
    val viewport: Viewport = Viewport(),
    /** Remote cursor in 0..1 remote coordinates. */
    val cursor: ViewPoint = ViewPoint(CENTRE, CENTRE),
)

private const val CENTRE = 0.5f

/**
 * Turns touch gestures into mouse actions on the remote computer, and keeps the zoom.
 * Gesture detection lives in the UI; this class only decides what each gesture means.
 *
 * Both modes: two-finger tap = right click, two-finger drag = scroll, pinch = zoom,
 * long press = right click, long press then move = drag with the left button held.
 */
class RemoteInputController(
    private val send: (FfiInputEvent) -> Unit,
    mode: InputMode,
) {
    private val _state = MutableStateFlow(RemoteViewState(mode))
    val state: StateFlow<RemoteViewState> = _state.asStateFlow()

    private var leftHeld = false
    private var longPressed = false
    private var scrolled = 0f

    fun setMode(mode: InputMode) {
        _state.value = _state.value.copy(mode = mode)
    }

    /** Zoom, pan or resize the picture, e.g. `changeView { it.fitted() }`. */
    fun changeView(change: (Viewport) -> Viewport) {
        val current = _state.value
        _state.value = current.copy(viewport = change(current.viewport))
    }

    fun tap(at: ViewPoint) {
        when (_state.value.mode) {
            InputMode.TOUCH -> moveTo(at)
            InputMode.MOUSE -> setCursor(_state.value.cursor, follow = false)
        }
        click(FfiMouseButton.LEFT)
    }

    fun twoFingerTap() = click(FfiMouseButton.RIGHT)

    fun longPress(at: ViewPoint) {
        if (_state.value.mode == InputMode.TOUCH) moveTo(at)
        longPressed = true
    }

    /** One finger started moving. In touch mode that drags with the left button. */
    fun dragStart(at: ViewPoint) {
        if (_state.value.mode == InputMode.TOUCH) {
            moveTo(at)
            pressLeft()
        }
    }

    fun dragBy(
        at: ViewPoint,
        dx: Float,
        dy: Float,
    ) {
        if (longPressed) pressLeft()
        when (_state.value.mode) {
            InputMode.TOUCH -> moveTo(at)
            InputMode.MOUSE -> moveBy(dx, dy)
        }
    }

    fun dragEnd() {
        when {
            leftHeld -> send(FfiInputEvent.Button(FfiMouseButton.LEFT, false))
            longPressed -> click(FfiMouseButton.RIGHT)
        }
        leftHeld = false
        longPressed = false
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

    private fun pressLeft() {
        if (leftHeld) return
        leftHeld = true
        send(FfiInputEvent.Button(FfiMouseButton.LEFT, true))
    }

    private fun click(button: FfiMouseButton) {
        send(FfiInputEvent.Button(button, true))
        send(FfiInputEvent.Button(button, false))
    }

    private fun moveTo(at: ViewPoint) {
        val current = _state.value
        setCursor(current.viewport.viewToRemote(at), follow = false)
    }

    private fun moveBy(
        dx: Float,
        dy: Float,
    ) {
        val current = _state.value
        val viewport = current.viewport
        val shownWidth = viewport.picture.width * viewport.zoom
        val shownHeight = viewport.picture.height * viewport.zoom
        if (shownWidth <= 0f || shownHeight <= 0f) return
        val cursor =
            ViewPoint(
                (current.cursor.x + dx / shownWidth).coerceIn(0f, 1f),
                (current.cursor.y + dy / shownHeight).coerceIn(0f, 1f),
            )
        setCursor(cursor, follow = true)
    }

    /** Sends the cursor position. When zoomed in, the view follows the cursor. */
    private fun setCursor(
        cursor: ViewPoint,
        follow: Boolean,
    ) {
        val current = _state.value
        val viewport =
            if (follow) current.viewport.following(current.viewport.remoteToView(cursor), FOLLOW_MARGIN_PX) else current.viewport
        _state.value = current.copy(cursor = cursor, viewport = viewport)
        send(FfiInputEvent.Pointer(cursor.x, cursor.y))
    }

    private companion object {
        const val SCROLL_STEP_PX = 40f
        const val FOLLOW_MARGIN_PX = 64f
    }
}
