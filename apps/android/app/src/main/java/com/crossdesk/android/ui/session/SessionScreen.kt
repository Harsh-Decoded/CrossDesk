package com.crossdesk.android.ui.session

import android.app.Activity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.crossdesk.android.AppPreferences
import com.crossdesk.android.ui.CrossDeskColors
import com.crossdesk.android.viewer.InputMode
import com.crossdesk.android.viewer.RemoteInputController
import com.crossdesk.android.viewer.SpecialKeys
import com.crossdesk.android.viewer.ViewerState
import com.crossdesk.android.viewer.ViewerViewModel
import com.crossdesk.android.viewer.Viewport
import kotlin.math.roundToInt

/** Full-screen remote session: picture, toolbar, cursor and extra keys. */
@Composable
fun SessionScreen(
    live: ViewerState.Live,
    viewModel: ViewerViewModel,
    preferences: AppPreferences,
) {
    val monitors = live.info.monitors
    var monitorId by remember { mutableStateOf(monitors.firstOrNull { it.primary }?.id ?: monitors.firstOrNull()?.id) }
    val monitor = monitors.firstOrNull { it.id == monitorId }
    val remoteWidth = monitor?.width?.toFloat() ?: DEFAULT_WIDTH
    val remoteHeight = monitor?.height?.toFloat() ?: DEFAULT_HEIGHT
    val canControl = live.permissions.controlInput

    val controller = remember { RemoteInputController(viewModel::send, preferences.inputMode) }
    val keys = remember { SpecialKeys(viewModel::send) }
    val view by controller.state.collectAsState()
    val held by keys.held.collectAsState()
    var keyboardOpen by remember { mutableStateOf(false) }
    var extraKeysOpen by remember { mutableStateOf(false) }
    var viewSize by remember { mutableStateOf(0 to 0) }

    LaunchedEffect(viewSize, remoteWidth, remoteHeight) {
        controller.changeView { it.resized(viewSize.first.toFloat(), viewSize.second.toFloat(), remoteWidth, remoteHeight) }
    }
    HideSystemBars()

    Column(modifier = Modifier.fillMaxSize().background(CrossDeskColors.RemoteBackground).imePadding()) {
        SessionToolbar(
            state =
                ToolbarState(
                    hostName = live.info.host.name,
                    code = live.info.shortAuthCode,
                    canControl = canControl,
                    mode = view.mode,
                    keyboardOpen = keyboardOpen,
                    extraKeysOpen = extraKeysOpen,
                    monitors = monitors,
                ),
            actions =
                ToolbarActions(
                    onToggleMode = {
                        val next = if (view.mode == InputMode.MOUSE) InputMode.TOUCH else InputMode.MOUSE
                        controller.setMode(next)
                        preferences.inputMode = next
                    },
                    onToggleKeyboard = { keyboardOpen = !keyboardOpen },
                    onToggleExtraKeys = { extraKeysOpen = !extraKeysOpen },
                    onShortcut = keys::pressTogether,
                    onFit = { controller.changeView { it.fitted() } },
                    onSelectMonitor = { id ->
                        monitorId = id
                        viewModel.selectMonitor(id)
                    },
                    onDisconnect = viewModel::disconnect,
                ),
        )
        Box(
            modifier =
                Modifier
                    .weight(1f)
                    .fillMaxWidth()
                    .clipToBounds()
                    .onSizeChanged { viewSize = it.width to it.height }
                    .pointerInput(controller, canControl) {
                        if (canControl) remoteGestures(controller) else viewOnlyGestures(controller)
                    },
        ) {
            ZoomedPicture(view.viewport) { modifier -> RemoteVideo(viewModel, modifier) }
            if (canControl && view.mode == InputMode.MOUSE) CursorOverlay(view.viewport.remoteToView(view.cursor))
        }
        if (canControl && extraKeysOpen) {
            Box(modifier = Modifier.background(CrossDeskColors.Toolbar).padding(vertical = 4.dp)) {
                ExtraKeysBar(keys, held)
            }
        }
        if (canControl && keyboardOpen) KeyboardCatcher(keys, viewModel::send)
    }
}

/** Places the picture where the viewport says: fitted, then zoomed and moved. */
@Composable
private fun ZoomedPicture(
    viewport: Viewport,
    content: @Composable (Modifier) -> Unit,
) {
    val picture = viewport.picture
    val left = (picture.left * viewport.zoom + viewport.offsetX).roundToInt()
    val top = (picture.top * viewport.zoom + viewport.offsetY).roundToInt()
    val width = (picture.width * viewport.zoom).roundToInt().coerceAtLeast(1)
    val height = (picture.height * viewport.zoom).roundToInt().coerceAtLeast(1)
    content(
        Modifier.layout { measurable, constraints ->
            // May be larger than the view when zoomed in; the parent clips it.
            val placeable = measurable.measure(Constraints.fixed(width, height))
            layout(constraints.maxWidth, constraints.maxHeight) { placeable.place(left, top) }
        },
    )
}

/** Remote screens are wide; hiding the status and navigation bars gives them room. */
@Composable
private fun HideSystemBars() {
    val view = LocalView.current
    DisposableEffect(view) {
        val window = (view.context as? Activity)?.window
        val bars = window?.let { WindowCompat.getInsetsController(it, view) }
        bars?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose { bars?.show(WindowInsetsCompat.Type.systemBars()) }
    }
}

private const val DEFAULT_WIDTH = 16f
private const val DEFAULT_HEIGHT = 9f
