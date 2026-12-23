package com.crossdesk.android.ui.people

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.DevicePicture
import com.crossdesk.android.look.Lamp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.CheckRow
import com.crossdesk.android.ui.parts.Hint
import com.crossdesk.android.ui.parts.Sheet
import com.crossdesk.android.ui.parts.SheetTitle
import com.crossdesk.android.ui.parts.TwoButtons
import uniffi.crossdesk_ffi.Answer
import uniffi.crossdesk_ffi.Ask
import uniffi.crossdesk_ffi.Rights

/** Someone wants to connect. Both answers have the same size, so neither looks like the right one. */
@Composable
fun AskSheet(
    ask: Ask,
    onAnswer: (Answer) -> Unit,
) {
    var rights by remember(ask.id) { mutableStateOf(ask.rights) }
    var always by remember(ask.id) { mutableStateOf(false) }

    Sheet(ask.title) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            DevicePicture(ask.platform, Lamp.LIT, 40.dp)
            Column {
                SheetTitle(ask.title)
                Hint(ask.about)
            }
        }
        CodeBox(ask.code, ask.codeHint)
        RightsBoxes(rights, onChange = { rights = it })
        CheckRow("Let it in without asking from now on", always, onChange = { always = it })
        TwoButtons {
            AppButton("Decline", { onAnswer(Answer(false, rights, always)) }, Modifier.weight(1f))
            AppButton("Allow", { onAnswer(Answer(true, rights, always)) }, Modifier.weight(1f), ButtonKind.MAIN)
        }
    }
}

/** Both people compare this code. A device that pretends to be another one shows a different code. */
@Composable
private fun CodeBox(
    code: String,
    hint: String,
) {
    val look = LocalLook.current
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .clip(look.round)
                .background(look.roles.group.color)
                .padding(horizontal = 16.dp, vertical = 12.dp),
    ) {
        Text(code, style = look.text.code)
        Hint(hint)
    }
}

@Composable
private fun RightsBoxes(
    rights: Rights,
    onChange: (Rights) -> Unit,
) {
    val look = LocalLook.current
    val words = look.brand.words
    Column {
        Text("It may", style = look.text.strong)
        CheckRow("See this screen", isTicked = true, onChange = null)
        CheckRow(words.mayControl, rights.control, onChange = { onChange(rights.copy(control = it)) })
        CheckRow(words.mayClipboard, rights.clipboard, onChange = { onChange(rights.copy(clipboard = it)) })
        CheckRow(words.mayFiles, rights.files, onChange = { onChange(rights.copy(files = it)) })
    }
}
