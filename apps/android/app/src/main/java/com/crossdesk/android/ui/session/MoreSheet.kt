package com.crossdesk.android.ui.session

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.DropDown
import com.crossdesk.android.ui.parts.Hint
import com.crossdesk.android.ui.parts.LOW
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.RowValue
import com.crossdesk.android.ui.parts.RowWords
import com.crossdesk.android.ui.parts.Rows
import com.crossdesk.android.ui.parts.Sheet
import com.crossdesk.android.ui.parts.SheetTitle
import com.crossdesk.android.ui.parts.SwitchRow
import com.crossdesk.android.viewer.LiveSession
import com.crossdesk.android.viewer.SessionTools
import uniffi.crossdesk_ffi.Quality

/** The name of the core for the keys that paste. */
private const val PASTE = "paste"

/** What there is no room for beside the picture. */
@Composable
fun MoreSheet(
    live: LiveSession,
    onChooseFiles: () -> Unit,
    onClose: () -> Unit,
) {
    val state by live.tools.collectAsState()
    Sheet("More") {
        // Upright, both stand above the picture.
        if (LocalRoom.current.isSideways) SheetTitle(live.remote.name, codeText(live, state.rights))
        if (state.rights.control) {
            Column {
                live.remote.keys.forEach { action ->
                    ActionRow(action.label, action.keys) {
                        live.press(action)
                        onClose()
                    }
                    if (action.id == PASTE && live.files.canBePasted(state.rights)) {
                        ActionRow("Paste files from this phone…") {
                            onClose()
                            onChooseFiles()
                        }
                    }
                }
            }
        }
        Options(live, state)
        AppButton("Done", onClose, Modifier.fillMaxWidth())
    }
}

/** [keys] are the ones that do the same on the keyboard there. */
@Composable
private fun ActionRow(
    label: String,
    keys: String = "",
    onClick: () -> Unit,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .clickable(role = Role.Button, onClick = onClick)
                .heightIn(min = LOW)
                .padding(horizontal = 4.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(label, Modifier.weight(1f))
        if (keys.isNotEmpty()) Hint(keys)
    }
}

@Composable
private fun Options(
    live: LiveSession,
    state: SessionTools,
) {
    val words = LocalLook.current.brand.words
    val qualities = words.qualities.associate { it.id to it.label }
    Rows {
        if (state.rights.hear) SoundRow(state, live::hearSound)
        if (state.rights.clipboard) {
            SwitchRow(words.mayClipboard, state.sharesClipboard, live::shareClipboard)
        }
        val choices = Quality.entries.map { it to qualities[it.name.lowercase()].orEmpty() }
        ListRow(end = { DropDown("Quality", state.quality, choices, live::pickQuality) }) { RowWords("Quality") }
        if (!live.remote.isPhone) {
            val screens = live.remote.screens.map { it.id to it.label }
            ListRow(end = { DropDown("Screen", state.screenId, screens, { id -> id?.let(live::pickScreen) }) }) { RowWords("Screen") }
        }
        // Who only watches needs the other pointer to follow what happens.
        val showsPointer = state.showsPointer.takeIf { state.rights.control }
        if (showsPointer != null) {
            SwitchRow("Show the other mouse pointer", showsPointer, live::showPointer)
        }
    }
}

/** Without a switch while there is no sound: nobody here can change that. */
@Composable
private fun SoundRow(
    state: SessionTools,
    onHear: (Boolean) -> Unit,
) {
    if (state.noSound == null || !state.hearsSound) {
        SwitchRow("Sound", state.hearsSound, onHear)
        return
    }
    ListRow {
        RowWords("Sound", state.noSound)
        RowValue("None")
    }
}
