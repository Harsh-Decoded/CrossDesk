package com.crossdesk.android.viewer

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FfiMouseButton

data class PictureSize(
    val width: Float,
    val height: Float,
)

/** What the session screen draws: the zoomed picture and the remote cursor. */
data class RemoteViewState(
    val mode: InputMode,
    val viewport: Viewport = Viewport(),
    /** Remote cursor in 0..1 remote coordinates. */
    val cursor: ViewPoint = ViewPoint(CENTRE, CENTRE),
)

private const val CENTRE = 0.5f

/** While the pointer moves, it stays this far away from the edge of what is shown. */
private const val FOLLOW_MARGIN_PX = 64f

/**
 * Turns touch gestures into mouse actions on the remote computer, and keeps the zoom.
 * Gesture detection lives in the UI; this class only decides what each gesture means.
 *
 * Both modes: two-finger tap = right click, two-finger drag = scroll, pinch = zoom,
 * long press = right click, long press then move = drag with the left button held.
 */
class RemoteInputController(
    send: (FfiInputEvent) -> Unit,
    mode: InputMode,
) {
    private val mouse = RemoteMouse(send)
    private val _state = MutableStateFlow(RemoteViewState(mode))
    val state: StateFlow<RemoteViewState> = _state.asStateFlow()

    /** How the picture started: it does so again when the phone is held the other way. */
    private var startedZoomedIn: Boolean? = null
    private var longPressed = false

    fun setMode(mode: InputMode) {
        _state.value = _state.value.copy(mode = mode)
    }

    /** Zooms or moves the picture. */
    fun changeView(change: (Viewport) -> Viewport) {
        val current = _state.value
        _state.value = current.copy(viewport = change(current.viewport))
    }

    /** The view or the picture has a new size. The zoom stays, unless the phone was turned. */
    fun layOut(
        view: PictureSize,
        remote: PictureSize,
        startZoomedIn: Boolean,
    ) {
        changeView { it.resized(view.width, view.height, remote.width, remote.height) }
        if (startZoomedIn == startedZoomedIn) return
        startedZoomedIn = startZoomedIn
        zoom(isIn = startZoomedIn)
    }

    fun zoom(isIn: Boolean) = changeView { if (isIn) it.zoomedIn(_state.value.cursor) else it.fitted() }

    fun tap(at: ViewPoint) {
        when (_state.value.mode) {
            InputMode.TOUCH -> moveTo(at)
            InputMode.MOUSE -> mouse.move(_state.value.cursor)
        }
        mouse.click(FfiMouseButton.LEFT)
    }

    fun twoFingerTap() = mouse.click(FfiMouseButton.RIGHT)

    fun longPress(at: ViewPoint) {
        if (_state.value.mode == InputMode.TOUCH) moveTo(at)
        longPressed = true
    }

    /** One finger started moving. In touch mode that drags with the left button. */
    fun dragStart(at: ViewPoint) {
        if (_state.value.mode == InputMode.TOUCH) {
            moveTo(at)
            mouse.pressLeft()
        }
    }

    fun dragBy(
        at: ViewPoint,
        dx: Float,
        dy: Float,
    ) {
        if (longPressed) mouse.pressLeft()
        val (mode, viewport, cursor) = _state.value
        when (mode) {
            InputMode.TOUCH -> moveTo(at)
            InputMode.MOUSE -> {
                val moved = viewport.moved(cursor, dx, dy)
                // When zoomed in, the view follows the pointer.
                showCursor(moved, viewport.following(viewport.remoteToView(moved), FOLLOW_MARGIN_PX))
            }
        }
    }

    fun dragEnd() {
        if (longPressed && !mouse.isLeftHeld) mouse.click(FfiMouseButton.RIGHT)
        cancel()
    }

    /** The gesture ended without a meaning, but no button may stay held. */
    fun cancel() {
        mouse.releaseLeft()
        longPressed = false
    }

    fun scroll(dy: Float) = mouse.scroll(dy)

    private fun moveTo(at: ViewPoint) {
        val viewport = _state.value.viewport
        showCursor(viewport.viewToRemote(at), viewport)
    }

    private fun showCursor(
        cursor: ViewPoint,
        viewport: Viewport,
    ) {
        _state.value = _state.value.copy(cursor = cursor, viewport = viewport)
        mouse.move(cursor)
    }
}
