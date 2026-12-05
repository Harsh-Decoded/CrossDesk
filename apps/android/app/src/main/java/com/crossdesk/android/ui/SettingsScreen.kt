package com.crossdesk.android.ui

import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import com.crossdesk.android.viewer.InputMode
import uniffi.crossdesk_ffi.FfiTrustedDevice

class SettingsActions(
    val onTheme: (ThemeChoice) -> Unit,
    val onInputMode: (InputMode) -> Unit,
    val onRevoke: (FfiTrustedDevice) -> Unit,
)

private val THEMES = listOf(ThemeChoice.SYSTEM to "System", ThemeChoice.LIGHT to "Light", ThemeChoice.DARK to "Dark")
private val MODES = listOf(InputMode.MOUSE to "Mouse", InputMode.TOUCH to "Touch")

@Composable
fun SettingsScreen(
    theme: ThemeChoice,
    inputMode: InputMode,
    trusted: List<FfiTrustedDevice>,
    version: String,
    actions: SettingsActions,
) {
    Page {
        SectionCard("Appearance") {
            SegmentedChoice(THEMES, theme, actions.onTheme)
        }
        SectionCard("Controlling a computer") {
            Hint("Mouse: drag to move the pointer, tap to click. Touch: tap exactly where you want to click.")
            SegmentedChoice(MODES, inputMode, actions.onInputMode)
        }
        SectionCard("Trusted devices") {
            if (trusted.isEmpty()) Hint("No trusted devices. Every connection needs your approval or the password.")
            trusted.forEach { entry ->
                DeviceRow(
                    name = entry.device.name,
                    detail = "${platformName(entry.device.platform)} · ${entry.device.deviceId}",
                    onClick = {},
                    trailing = { TextButton(onClick = { actions.onRevoke(entry) }) { Text("Remove") } },
                )
            }
        }
        SectionCard("About") {
            Text("CrossDesk $version")
            Hint("Icons from Lucide (ISC licence).")
        }
    }
}
