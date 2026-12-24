package com.crossdesk.android.ui.settings

import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.crossdesk.android.core.Subject
import com.crossdesk.android.core.TaskProblem
import com.crossdesk.android.core.about
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.ui.LocalPhone
import com.crossdesk.android.ui.parts.CopyButton
import com.crossdesk.android.ui.parts.DropDown
import com.crossdesk.android.ui.parts.LinkRow
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.Page
import com.crossdesk.android.ui.parts.RadioRow
import com.crossdesk.android.ui.parts.RowValue
import com.crossdesk.android.ui.parts.RowWords
import com.crossdesk.android.ui.parts.Rows
import com.crossdesk.android.ui.parts.Section
import com.crossdesk.android.ui.parts.SwitchRow
import com.crossdesk.android.ui.parts.WarningRow
import com.crossdesk.android.viewer.InputMode
import uniffi.crossdesk_ffi.Overview
import uniffi.crossdesk_ffi.SettingsState
import uniffi.crossdesk_ffi.Theme
import uniffi.crossdesk_ffi.ThisDevice
import uniffi.crossdesk_ffi.Words

class SettingsActions(
    val onShareSound: (Boolean) -> Unit,
    val onShareClipboard: (Boolean) -> Unit,
    val onShareFiles: (Boolean) -> Unit,
    val onPickMode: (InputMode) -> Unit,
    val onPickTheme: (Theme) -> Unit,
    val onActivity: () -> Unit,
)

@Composable
fun SettingsPage(
    overview: Overview,
    inputMode: InputMode,
    /** Android was asked whether the app may record the sound, and the answer was no. */
    isSoundRefused: Boolean,
    problem: TaskProblem?,
    version: String,
    actions: SettingsActions,
    onBack: () -> Unit,
) {
    val look = LocalLook.current.brand.look
    Page("Settings", onBack) {
        if (look.canBeSeen) {
            ThisPhoneSettings(overview.here, actions.onActivity)
            Sharing(overview.settings, isSoundRefused, problem, actions)
        }
        if (look.canConnect) ControllingAComputer(inputMode, actions.onPickMode)
        Section("Appearance") { ThemeChoice(overview.settings.theme, problem.about(Subject.THEME), actions.onPickTheme) }
        About(version)
    }
}

@Composable
private fun ThisPhoneSettings(
    here: ThisDevice,
    onActivity: () -> Unit,
) {
    val address = here.addresses.firstOrNull()
    Section("This phone") {
        Rows {
            ListRow {
                RowWords("Name", "From Android’s settings")
                RowValue(here.name)
            }
            ListRow(end = address?.let { { CopyButton(it) } }) {
                RowWords("Address on your network", address ?: LocalLook.current.brand.words.noNetwork)
            }
            LinkRow("Activity", onActivity)
        }
    }
}

@Composable
private fun Sharing(
    settings: SettingsState,
    isSoundRefused: Boolean,
    problem: TaskProblem?,
    actions: SettingsActions,
) {
    val words = LocalLook.current.brand.words
    Section("Sharing") {
        Rows {
            SwitchRow("Share the sound", settings.shareSound, actions.onShareSound, problem.about(Subject.SOUND), words.soundHint)
            if (isSoundRefused) SoundRefused()
            SwitchRow(words.mayClipboard, settings.shareClipboard, actions.onShareClipboard, problem.about(Subject.CLIPBOARD))
            SwitchRow(words.mayFiles, settings.shareFiles, actions.onShareFiles, problem.about(Subject.FILES))
        }
    }
}

/** Android asks at most twice. After that, only its settings help. */
@Composable
private fun SoundRefused() {
    val refused = LocalLook.current.brand.hints.soundRefused
    WarningRow(refused)
    refused.action?.let { LinkRow(it, LocalPhone.current::openAppSettings) }
}

@Composable
private fun ControllingAComputer(
    mode: InputMode,
    onPick: (InputMode) -> Unit,
) {
    val words = LocalLook.current.brand.words
    Section("Controlling a computer") {
        Rows(Modifier.selectableGroup()) {
            InputMode.entries.forEach { RadioRow(it.label, words.hintOf(it), it == mode, onPick = { onPick(it) }) }
        }
    }
}

private fun Words.hintOf(mode: InputMode) =
    when (mode) {
        InputMode.MOUSE -> mouseHint
        InputMode.TOUCH -> touchHint
    }

@Composable
private fun ThemeChoice(
    theme: Theme,
    problem: String?,
    onPick: (Theme) -> Unit,
) {
    val labels =
        LocalLook.current.brand.words.themes
            .associate { it.id to it.label }
    val choices = Theme.entries.map { it to labels[it.name.lowercase()].orEmpty() }
    Rows {
        ListRow(end = { DropDown("Theme", theme, choices, onPick) }) { RowWords("Theme", problem = problem) }
    }
}

@Composable
private fun About(version: String) {
    val phone = LocalPhone.current
    val look = LocalLook.current.brand.look
    Section("About") {
        Rows {
            ListRow { RowWords(look.company, "Version $version") }
            look.privacy?.let { address -> LinkRow("Privacy policy", { phone.openWebPage(address) }) }
        }
    }
}
