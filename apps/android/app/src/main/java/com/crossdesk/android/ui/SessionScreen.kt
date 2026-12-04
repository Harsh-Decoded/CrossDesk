package com.crossdesk.android.ui

import android.view.KeyEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.nativeKeyCode
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.AwaitPointerEventScope
import androidx.compose.ui.input.pointer.PointerInputScope
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import com.crossdesk.android.viewer.FittedPicture
import com.crossdesk.android.viewer.H264Decoder
import com.crossdesk.android.viewer.KeyMap
import com.crossdesk.android.viewer.RemoteGeometry
import com.crossdesk.android.viewer.ViewerState
import com.crossdesk.android.viewer.ViewerViewModel
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FfiMouseButton
import kotlin.math.abs

@Composable
fun SessionScreen(
    live: ViewerState.Live,
    viewModel: ViewerViewModel,
) {
    val monitor = live.info.monitors.firstOrNull { it.primary } ?: live.info.monitors.firstOrNull()
    val remoteWidth = monitor?.width?.toFloat() ?: DEFAULT_WIDTH
    val remoteHeight = monitor?.height?.toFloat() ?: DEFAULT_HEIGHT
    var viewSize by remember { mutableStateOf(IntSize.Zero) }
    val picture = RemoteGeometry.fit(viewSize.width.toFloat(), viewSize.height.toFloat(), remoteWidth, remoteHeight)
    val canControl = live.permissions.controlInput
    val touch = if (canControl) Modifier.pointerInput(picture) { remoteGestures(picture, viewModel::send) } else Modifier

    Column(modifier = Modifier.fillMaxSize().background(Color.Black)) {
        Toolbar(live, canControl, viewModel)
        Box(
            modifier = Modifier.fillMaxSize().onSizeChanged { viewSize = it }.then(touch),
            contentAlignment = Alignment.Center,
        ) {
            RemoteVideo(viewModel, Modifier.aspectRatio(remoteWidth / remoteHeight))
        }
    }
}

@Composable
private fun Toolbar(
    live: ViewerState.Live,
    canControl: Boolean,
    viewModel: ViewerViewModel,
) {
    var typing by remember { mutableStateOf(false) }
    Row(
        modifier = Modifier.fillMaxWidth().background(CrossDeskColors.Live).padding(horizontal = 12.dp, vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(live.info.host.name, fontWeight = FontWeight.Bold, color = CrossDeskColors.Ink)
            Text("Code ${live.info.shortAuthCode}", color = CrossDeskColors.Ink)
        }
        if (canControl) {
            TextButton(onClick = { typing = !typing }) { Text(if (typing) "Hide keyboard" else "Keyboard") }
        }
        TextButton(onClick = viewModel::disconnect) { Text("Disconnect") }
    }
    if (typing && canControl) KeyboardCatcher(viewModel::send)
}

/** An invisible text field: it opens the soft keyboard and forwards what is typed. */
@Composable
private fun KeyboardCatcher(send: (FfiInputEvent) -> Unit) {
    val focus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    BasicTextField(
        value = "",
        onValueChange = { typed -> if (typed.isNotEmpty()) send(FfiInputEvent.Text(typed)) },
        modifier =
            Modifier.size(1.dp).focusRequester(focus).onKeyEvent { event ->
                val keyCode = event.key.nativeKeyCode
                if (isTypedAsText(keyCode)) return@onKeyEvent false
                val evdev = KeyMap.toEvdev(keyCode) ?: return@onKeyEvent false
                send(FfiInputEvent.Key(evdev.toUInt(), event.type == KeyEventType.KeyDown))
                true
            },
    )
    LaunchedEffect(Unit) {
        focus.requestFocus()
        keyboard?.show()
    }
}

/** Letters, digits and space arrive through the text field; other keys go as key presses. */
private fun isTypedAsText(keyCode: Int): Boolean =
    keyCode in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z ||
        keyCode in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9 ||
        keyCode == KeyEvent.KEYCODE_SPACE

@Composable
private fun RemoteVideo(
    viewModel: ViewerViewModel,
    modifier: Modifier,
) {
    val decoderHolder = remember { DecoderHolder() }
    AndroidView(
        modifier = modifier,
        factory = { context ->
            SurfaceView(context).apply {
                holder.addCallback(
                    object : SurfaceHolder.Callback {
                        override fun surfaceCreated(holder: SurfaceHolder) {
                            val decoder = H264Decoder(holder.surface) { viewModel.requestKeyframe() }
                            decoderHolder.decoder = decoder
                            viewModel.frameSink = decoder::decode
                            viewModel.requestKeyframe()
                        }

                        override fun surfaceChanged(
                            holder: SurfaceHolder,
                            format: Int,
                            width: Int,
                            height: Int,
                        ) = Unit

                        override fun surfaceDestroyed(holder: SurfaceHolder) {
                            viewModel.frameSink = null
                            decoderHolder.release()
                        }
                    },
                )
            }
        },
    )
    DisposableEffect(Unit) {
        onDispose {
            viewModel.frameSink = null
            decoderHolder.release()
        }
    }
}

private class DecoderHolder {
    var decoder: H264Decoder? = null

    fun release() {
        decoder?.release()
        decoder = null
    }
}

private enum class Gesture { TAP, LONG_PRESS, DRAG, SCROLL }

/**
 * Touch to mouse: tap = left click, long press = right click, one-finger drag = left drag,
 * two-finger vertical move = scroll wheel.
 */
private suspend fun PointerInputScope.remoteGestures(
    picture: FittedPicture,
    send: (FfiInputEvent) -> Unit,
) {
    val moveTo = { position: Offset ->
        val (x, y) = RemoteGeometry.toRemote(position.x, position.y, picture)
        send(FfiInputEvent.Pointer(x, y))
    }
    val click = { button: FfiMouseButton ->
        send(FfiInputEvent.Button(button, true))
        send(FfiInputEvent.Button(button, false))
    }
    awaitEachGesture {
        val down = awaitFirstDown()
        moveTo(down.position)
        val gesture =
            withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
                classify(down.position, viewConfiguration.touchSlop)
            } ?: Gesture.LONG_PRESS
        when (gesture) {
            Gesture.TAP -> click(FfiMouseButton.LEFT)
            Gesture.LONG_PRESS -> {
                click(FfiMouseButton.RIGHT)
                followPointers { }
            }
            Gesture.DRAG -> {
                send(FfiInputEvent.Button(FfiMouseButton.LEFT, true))
                followPointers { pointers -> moveTo(pointers.first()) }
                send(FfiInputEvent.Button(FfiMouseButton.LEFT, false))
            }
            Gesture.SCROLL -> scroll(send)
        }
    }
}

private suspend fun AwaitPointerEventScope.classify(
    start: Offset,
    touchSlop: Float,
): Gesture {
    while (true) {
        val pressed = awaitPointerEvent().changes.filter { it.pressed }
        when {
            pressed.isEmpty() -> return Gesture.TAP
            pressed.size >= 2 -> return Gesture.SCROLL
            (pressed.first().position - start).getDistance() > touchSlop -> return Gesture.DRAG
        }
    }
}

/** Calls [onMove] with the finger positions until every finger is lifted. */
private suspend fun AwaitPointerEventScope.followPointers(onMove: (List<Offset>) -> Unit) {
    while (true) {
        val event = awaitPointerEvent()
        val pressed = event.changes.filter { it.pressed }
        if (pressed.isEmpty()) return
        onMove(pressed.map { it.position })
        event.changes.forEach { it.consume() }
    }
}

private suspend fun AwaitPointerEventScope.scroll(send: (FfiInputEvent) -> Unit) {
    var travelled = 0f
    while (true) {
        val event = awaitPointerEvent()
        val pressed = event.changes.filter { it.pressed }
        if (pressed.isEmpty()) return
        travelled += pressed.first().positionChange().y
        if (abs(travelled) >= SCROLL_STEP_PX) {
            // Fingers moving up scroll the page down, like on a touchpad.
            send(FfiInputEvent.Wheel(0, if (travelled < 0) 1 else -1))
            travelled = 0f
        }
        event.changes.forEach { it.consume() }
    }
}

private const val SCROLL_STEP_PX = 40f
private const val DEFAULT_WIDTH = 16f
private const val DEFAULT_HEIGHT = 9f
