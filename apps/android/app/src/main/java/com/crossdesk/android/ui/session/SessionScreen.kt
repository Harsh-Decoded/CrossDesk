package com.crossdesk.android.ui.session

import android.app.Activity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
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
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.crossdesk.android.AppPreferences
import com.crossdesk.android.ui.CrossDeskColors
import com.crossdesk.android.viewer.InputMode
import com.crossdesk.android.viewer.KeyMap
import com.crossdesk.android.viewer.RemoteInputController
import com.crossdesk.android.viewer.SpecialKeys
import com.crossdesk.android.viewer.ViewerState
import com.crossdesk.android.viewer.ViewerViewModel
import com.crossdesk.android.viewer.Viewport
import uniffi.crossdesk_ffi.FfiInputEvent
import kotlin.math.roundToInt

/** Full-screen remote session: picture, toolbar, cursor and extra keys. */
@Composable
fun SessionScreen(
    live: ViewerState.Live,
    viewModel: ViewerViewModel,
    preferences: AppPreferences,
    topBar: @Composable () -> Unit = {},
) {
    val monitors = live.info.monitors
    var monitorId by remember { mutableStateOf(monitors.firstOrNull { it.primary }?.id ?: monitors.firstOrNull()?.id) }
    val monitor = monitors.firstOrNull { it.id == monitorId }
    val remoteWidth = monitor?.width?.toFloat() ?: DEFAULT_WIDTH
    val remoteHeight = monitor?.height?.toFloat() ?: DEFAULT_HEIGHT
    val canControl = live.permissions.controlInput
    val phone = KeyMap.isPhone(live.info.host.platform)

    val controller = remember { RemoteInputController(viewModel::send, preferences.inputMode) }
    val keys = remember { SpecialKeys(viewModel::send) }
    val view by controller.state.collectAsState()
    var keyboardOpen by remember { mutableStateOf(false) }
    var extraKeysOpen by remember { mutableStateOf(false) }
    var viewSize by remember { mutableStateOf(0 to 0) }

    LaunchedEffect(viewSize, remoteWidth, remoteHeight) {
        controller.changeView { it.resized(viewSize.first.toFloat(), viewSize.second.toFloat(), remoteWidth, remoteHeight) }
    }
    // The keyboard can also be closed with the Back gesture; the toolbar button must follow.
    val imeVisible = WindowInsets.ime.getBottom(LocalDensity.current) > 0
    LaunchedEffect(imeVisible) { if (!imeVisible) keyboardOpen = false }
    FullScreenSession()

    // Android shows the status bar again while the keyboard is open, and some screens have a camera cutout:
    // the safe drawing area keeps the toolbar clear of both.
    Column(modifier = Modifier.fillMaxSize().background(CrossDeskColors.Toolbar).safeDrawingPadding()) {
        topBar()
        SessionToolbar(
            state =
                ToolbarState(
                    hostName = live.info.host.name,
                    code = live.info.shortAuthCode,
                    canControl = canControl,
                    phone = phone,
                    canShareClipboard = live.permissions.clipboard,
                    clipboardSync = live.clipboardSync,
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
                    onToggleClipboard = { viewModel.setClipboardSync(!live.clipboardSync) },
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
                    .background(CrossDeskColors.RemoteBackground)
                    .clipToBounds()
                    .onSizeChanged { viewSize = it.width to it.height }
                    .pointerInput(controller, canControl) {
                        if (canControl) remoteGestures(controller) else viewOnlyGestures(controller)
                    },
        ) {
            ZoomedPicture(view.viewport) { modifier -> RemoteVideo(viewModel, modifier) }
            if (canControl && view.mode == InputMode.MOUSE) CursorOverlay(view.viewport.remoteToView(view.cursor))
        }
        if (canControl) KeysUnderPicture(phone, extraKeysOpen, keyboardOpen, keys, viewModel::send)
    }
}

/** Phones get their navigation buttons; computers get the extra keys bar when it is open. */
@Composable
private fun KeysUnderPicture(
    phone: Boolean,
    extraKeysOpen: Boolean,
    keyboardOpen: Boolean,
    keys: SpecialKeys,
    send: (FfiInputEvent) -> Unit,
) {
    val held by keys.held.collectAsState()
    if (phone) {
        PhoneNavBar { button -> keys.pressTogether(button.evdevs) }
    } else if (extraKeysOpen) {
        Box(modifier = Modifier.padding(vertical = 4.dp)) { ExtraKeysBar(keys, held) }
    }
    if (keyboardOpen) KeyboardCatcher(keys, send)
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

/**
 * Remote screens are wide, so the status and navigation bars are hidden. Their icons are made light
 * because the session is dark even when the app uses the light theme.
 */
@Composable
private fun FullScreenSession() {
    val view = LocalView.current
    DisposableEffect(view) {
        val window = (view.context as? Activity)?.window
        val bars = window?.let { WindowCompat.getInsetsController(it, view) }
        val lightIcons = bars?.isAppearanceLightStatusBars ?: false
        bars?.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars?.isAppearanceLightStatusBars = false
        bars?.isAppearanceLightNavigationBars = false
        bars?.hide(WindowInsetsCompat.Type.systemBars())
        onDispose {
            bars?.show(WindowInsetsCompat.Type.systemBars())
            bars?.isAppearanceLightStatusBars = lightIcons
            bars?.isAppearanceLightNavigationBars = lightIcons
        }
    }
}

private const val DEFAULT_WIDTH = 16f
private const val DEFAULT_HEIGHT = 9f
