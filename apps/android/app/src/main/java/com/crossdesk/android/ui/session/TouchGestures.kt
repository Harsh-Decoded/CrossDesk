package com.crossdesk.android.ui.session

import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectTransformGestures
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerEvent
import androidx.compose.ui.input.pointer.PointerInputChange
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.changedToUpIgnoreConsumed
import com.crossdesk.android.viewer.RemoteInputController
import com.crossdesk.android.viewer.ViewPoint
import kotlin.math.abs

private enum class Gesture { TAP, LONG_PRESS, DRAG, TWO_FINGER_TAP, TWO_FINGERS, CANCELLED }

private fun Offset.toPoint() = ViewPoint(x, y)

/** Finds which gesture the fingers make and hands it to [controller]. */
suspend fun PointerInputScope.remoteGestures(controller: RemoteInputController) {
    try {
        awaitEachGesture { oneGesture(controller) }
    } finally {
        // The phone was turned, or the right to control was taken away.
        controller.cancel()
    }
}

private suspend fun AwaitPointerEventScope.oneGesture(controller: RemoteInputController) {
    val down = awaitFirstDown()
    val slop = viewConfiguration.touchSlop
    val gesture =
        withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
            classify(down, slop)
        } ?: Gesture.LONG_PRESS
    when (gesture) {
        Gesture.TAP -> controller.tap(down.position.toPoint())
        Gesture.TWO_FINGER_TAP -> controller.twoFingerTap()
        Gesture.LONG_PRESS -> {
            controller.longPress(down.position.toPoint())
            // Small trembles after a long press must not turn a right click into a drag.
            followOneFinger(controller, ignoreWithin = slop, origin = down.position)
        }
        Gesture.DRAG -> {
            controller.dragStart(down.position.toPoint())
            followOneFinger(controller, ignoreWithin = 0f, origin = down.position)
        }
        Gesture.TWO_FINGERS -> followTwoFingers(controller, slop)
        Gesture.CANCELLED -> Unit
    }
}

private suspend fun AwaitPointerEventScope.classify(
    down: PointerInputChange,
    touchSlop: Float,
): Gesture {
    val starts = mutableMapOf(down.id to down.position)
    var sawTwoFingers = false
    while (true) {
        val event = awaitPointerEvent()
        val pressed = event.changes.filter { it.pressed }
        pressed.filter { it.id !in starts }.forEach { starts[it.id] = it.position }
        if (pressed.size >= 2) sawTwoFingers = true
        val moved = pressed.any { (it.position - starts.getValue(it.id)).getDistance() > touchSlop }
        when {
            event.isTakenByAndroid -> return Gesture.CANCELLED
            pressed.isEmpty() -> return if (sawTwoFingers) Gesture.TWO_FINGER_TAP else Gesture.TAP
            moved -> return if (sawTwoFingers) Gesture.TWO_FINGERS else Gesture.DRAG
        }
    }
}

private suspend fun AwaitPointerEventScope.followOneFinger(
    controller: RemoteInputController,
    ignoreWithin: Float,
    origin: Offset,
) {
    var moving = ignoreWithin <= 0f
    while (true) {
        val event = awaitPointerEvent()
        val finger = event.changes.firstOrNull { it.pressed }
        if (finger == null) {
            if (event.isTakenByAndroid) controller.cancel() else controller.dragEnd()
            return
        }
        if (!moving) moving = (finger.position - origin).getDistance() > ignoreWithin
        if (moving) {
            val delta = finger.position - finger.previousPosition
            controller.dragBy(finger.position.toPoint(), delta.x, delta.y)
        }
        event.consumeAll()
    }
}

/** Two fingers either pinch (zoom and pan) or move together (scroll); decided once. */
private suspend fun AwaitPointerEventScope.followTwoFingers(
    controller: RemoteInputController,
    touchSlop: Float,
) {
    var pinching: Boolean? = null
    var spanChange = 0f
    var travel = 0f
    while (true) {
        val event = awaitPointerEvent()
        val fingers = event.changes.filter { it.pressed }
        if (fingers.size < 2) return
        val (first, second) = fingers
        val span = (first.position - second.position).getDistance()
        val previousSpan = (first.previousPosition - second.previousPosition).getDistance()
        val centre = (first.position + second.position) / 2f
        val previousCentre = (first.previousPosition + second.previousPosition) / 2f
        val move = centre - previousCentre
        if (pinching == null) {
            spanChange += span - previousSpan
            travel += move.y
            if (abs(spanChange) > touchSlop) {
                pinching = true
            } else if (abs(travel) > touchSlop) {
                pinching = false
            }
        }
        when (pinching) {
            true -> if (previousSpan > 0f) controller.pinch(span / previousSpan, centre.toPoint(), move)
            false -> controller.scroll(move.y)
            null -> Unit
        }
        event.consumeAll()
    }
}

/** Without control permission the picture can still be zoomed and moved. */
suspend fun PointerInputScope.viewOnlyGestures(controller: RemoteInputController) {
    detectTransformGestures { centroid, pan, zoom, _ -> controller.pinch(zoom, centroid.toPoint(), pan) }
}

private fun RemoteInputController.pinch(
    factor: Float,
    focus: ViewPoint,
    pan: Offset,
) = changeView { it.zoomedBy(factor, focus).pannedBy(pan.x, pan.y) }

/** The finger is still there, but it means something to Android, for example the swipe for "Back". */
private val PointerEvent.isTakenByAndroid get() = changes.any { it.changedToUpIgnoreConsumed() && it.isConsumed }

private fun PointerEvent.consumeAll() = changes.forEach { it.consume() }
