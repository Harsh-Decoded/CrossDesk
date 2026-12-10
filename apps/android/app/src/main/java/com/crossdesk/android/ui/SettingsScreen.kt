package com.crossdesk.android.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.text.font.FontWeight
import com.crossdesk.android.viewer.InputMode
import uniffi.crossdesk_ffi.FfiHostConfig

data class SettingsState(
    val deviceName: String,
    val host: FfiHostConfig,
    val theme: ThemeChoice,
    val inputMode: InputMode,
    val version: String,
)

class SettingsActions(
    val onHostConfig: (FfiHostConfig) -> Unit,
    val onTheme: (ThemeChoice) -> Unit,
    val onInputMode: (InputMode) -> Unit,
)

private val THEMES = listOf(ThemeChoice.SYSTEM to "System", ThemeChoice.LIGHT to "Light", ThemeChoice.DARK to "Dark")
private val MODES = listOf(InputMode.MOUSE to "Mouse", InputMode.TOUCH to "Touch")

/** Same sections and wording as the desktop settings. Every change is saved at once. */
@Composable
fun SettingsScreen(
    state: SettingsState,
    actions: SettingsActions,
) {
    val host = state.host
    Page(title = "Settings") {
        Hint("Changes are saved and applied right away.")
        SectionCard("This device") {
            Column {
                Text("Name shown to others")
                Text(state.deviceName, fontWeight = FontWeight.SemiBold)
                Hint("This is the phone's name in Android settings.")
            }
        }
        SectionCard("Who can connect") {
            SwitchRow(
                label = "Let people ask to join",
                hint = "You approve each request on this screen.",
                checked = host.allowAttended,
                onChange = { actions.onHostConfig(host.copy(allowAttended = it)) },
            )
        }
        SectionCard("Sharing") {
            SwitchRow(
                label = "Share the clipboard",
                hint = "Text you copy on one device can be pasted on the other.",
                checked = host.clipboardEnabled,
                onChange = { actions.onHostConfig(host.copy(clipboardEnabled = it)) },
            )
            SwitchRow(
                label = "Allow file transfers",
                checked = host.fileTransferEnabled,
                onChange = { actions.onHostConfig(host.copy(fileTransferEnabled = it)) },
            )
        }
        SectionCard("Appearance") {
            SegmentedChoice(THEMES, state.theme, actions.onTheme)
        }
        SectionCard("Controlling a computer") {
            Hint("Mouse: drag to move the pointer, tap to click. Touch: tap exactly where you want to click.")
            SegmentedChoice(MODES, state.inputMode, actions.onInputMode)
        }
        SectionCard("About") {
            Text("CrossDesk ${state.version}")
            Hint("Icons from Lucide (ISC licence).")
        }
    }
}
