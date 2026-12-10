package com.crossdesk.android.ui.session

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Checkbox
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconToggleButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.crossdesk.android.R
import com.crossdesk.android.ui.CrossDeskColors
import com.crossdesk.android.viewer.InputMode
import com.crossdesk.android.viewer.KeyMap
import uniffi.crossdesk_ffi.FfiMonitor

/** What the toolbar shows and what its buttons do. */
class ToolbarActions(
    val onToggleMode: () -> Unit,
    val onToggleKeyboard: () -> Unit,
    val onToggleExtraKeys: () -> Unit,
    val onToggleClipboard: () -> Unit,
    val onShortcut: (List<Int>) -> Unit,
    val onFit: () -> Unit,
    val onSelectMonitor: (UInt) -> Unit,
    val onDisconnect: () -> Unit,
)

data class ToolbarState(
    val hostName: String,
    val code: String,
    val canControl: Boolean,
    val phone: Boolean,
    val canShareClipboard: Boolean,
    val clipboardSync: Boolean,
    val mode: InputMode,
    val keyboardOpen: Boolean,
    val extraKeysOpen: Boolean,
    val monitors: List<FfiMonitor>,
)

/** Icon toolbar of a remote session on the phone. */
@Composable
fun SessionToolbar(
    state: ToolbarState,
    actions: ToolbarActions,
) {
    Row(
        modifier = Modifier.fillMaxWidth().background(CrossDeskColors.Toolbar).padding(horizontal = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f).padding(horizontal = 8.dp)) {
            Text(
                state.hostName,
                color = CrossDeskColors.OnToolbar,
                fontWeight = FontWeight.Bold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                if (state.canControl) state.code else "View only · ${state.code}",
                color = CrossDeskColors.OnToolbarSoft,
                style = MaterialTheme.typography.labelMedium,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }
        if (state.canControl) {
            val mouse = state.mode == InputMode.MOUSE
            ToolbarIcon(
                icon = if (mouse) R.drawable.ic_mouse_mode else R.drawable.ic_touch_mode,
                label = if (mouse) "Mouse mode. Tap for touch mode" else "Touch mode. Tap for mouse mode",
                onClick = actions.onToggleMode,
            )
            ToolbarToggle(R.drawable.ic_keyboard, "Keyboard", state.keyboardOpen, actions.onToggleKeyboard)
            // Ctrl, Alt, F-keys... mean nothing to a phone; it gets its own buttons instead.
            if (!state.phone) ToolbarToggle(R.drawable.ic_special_keys, "Extra keys", state.extraKeysOpen, actions.onToggleExtraKeys)
        }
        ToolbarIcon(R.drawable.ic_fit, "Fit to screen", onClick = actions.onFit)
        MoreMenu(state, actions)
        ToolbarIcon(R.drawable.ic_disconnect, "Disconnect", tint = CrossDeskColors.Danger, onClick = actions.onDisconnect)
    }
}

@Composable
private fun MoreMenu(
    state: ToolbarState,
    actions: ToolbarActions,
) {
    var open by remember { mutableStateOf(false) }
    Box {
        ToolbarIcon(R.drawable.ic_more, "More") { open = true }
        DropdownMenu(expanded = open, onDismissRequest = { open = false }) {
            if (state.canControl) {
                val shortcuts = if (state.phone) KeyMap.phoneActions else KeyMap.shortcuts
                shortcuts.forEach { shortcut ->
                    DropdownMenuItem(
                        text = { Text(shortcut.label) },
                        onClick = {
                            open = false
                            actions.onShortcut(shortcut.evdevs)
                        },
                    )
                }
            }
            if (state.canShareClipboard) {
                HorizontalDivider()
                DropdownMenuItem(
                    text = { Text("Share the clipboard") },
                    trailingIcon = { Checkbox(checked = state.clipboardSync, onCheckedChange = null) },
                    onClick = {
                        open = false
                        actions.onToggleClipboard()
                    },
                )
            }
            if (state.monitors.size > 1) {
                HorizontalDivider()
                state.monitors.forEach { monitor ->
                    DropdownMenuItem(
                        text = { Text("${monitor.name} (${monitor.width}×${monitor.height})") },
                        onClick = {
                            open = false
                            actions.onSelectMonitor(monitor.id)
                        },
                    )
                }
            }
        }
    }
}

@Composable
private fun ToolbarIcon(
    @DrawableRes icon: Int,
    label: String,
    tint: Color = CrossDeskColors.OnToolbar,
    onClick: () -> Unit,
) {
    IconButton(onClick = onClick) {
        Icon(painterResource(icon), contentDescription = label, tint = tint)
    }
}

@Composable
private fun ToolbarToggle(
    @DrawableRes icon: Int,
    label: String,
    checked: Boolean,
    onToggle: () -> Unit,
) {
    IconToggleButton(checked = checked, onCheckedChange = { onToggle() }) {
        Icon(painterResource(icon), contentDescription = label, tint = if (checked) CrossDeskColors.Live else CrossDeskColors.OnToolbar)
    }
}
