package com.crossdesk.android.ui.session

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.DevicePicture
import com.crossdesk.android.look.Ground
import com.crossdesk.android.look.Lamp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.Hint
import com.crossdesk.android.ui.parts.InFrame
import com.crossdesk.android.ui.parts.Labelled
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.PasswordField
import com.crossdesk.android.ui.parts.unreachableBehindASheet
import uniffi.crossdesk_ffi.Note

class NoteActions(
    /** Without a password, the person there is asked. */
    val onConnect: (password: String?) -> Unit,
    val onForget: () -> Unit,
    val onClose: () -> Unit,
)

/** Before and after a session: what happens, and what to do next. */
@Composable
fun NotePage(
    platform: String,
    note: Note,
    actions: NoteActions,
) {
    val room = LocalRoom.current
    Column(Modifier.fillMaxSize()) {
        InFrame { Spacer(Modifier.height(room.top)) }
        InTheMiddle {
            DevicePicture(platform, if (note.isThere) Lamp.LIT else Lamp.DARK, 64.dp, ground = Ground.PAGE)
            WhatHappens(note)
            if (note.busy) BusyBar()
            note.code?.let { CodeToCompare(it, note.codeHint) }
            note.password?.let { PasswordQuestion(it, isMain = note.again == null, onConnect = actions.onConnect) }
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                note.again?.let {
                    AppButton(it, { actions.onConnect(null) }, Modifier.fillMaxWidth(), ButtonKind.MAIN)
                }
                if (note.canForget) {
                    AppButton("Forget this device…", actions.onForget, Modifier.fillMaxWidth(), ButtonKind.DANGER)
                }
                AppButton(note.close, actions.onClose, Modifier.fillMaxWidth(), ButtonKind.PAGE)
            }
        }
    }
}

/** In the middle of the page, or from its top on if it has to scroll. */
@Composable
private fun InTheMiddle(content: @Composable ColumnScope.() -> Unit) {
    val room = LocalRoom.current
    var height by remember { mutableStateOf(0.dp) }
    val density = LocalDensity.current
    Box(
        modifier =
            Modifier
                .fillMaxSize()
                .onSizeChanged { height = with(density) { it.height.toDp() } }
                .verticalScroll(rememberScrollState())
                .unreachableBehindASheet(),
    ) {
        Column(
            modifier =
                Modifier
                    .fillMaxWidth()
                    .heightIn(min = height)
                    .padding(room.sides(top = 24.dp, bottom = room.bottom(24.dp), least = 28.dp, widest = 420.dp)),
            verticalArrangement = Arrangement.spacedBy(22.dp, Alignment.CenterVertically),
            horizontalAlignment = Alignment.CenterHorizontally,
            content = content,
        )
    }
}

@Composable
private fun WhatHappens(note: Note) {
    val look = LocalLook.current
    Column(
        // The page stays while the message changes, so a screen reader has to be told.
        modifier = Modifier.semantics(mergeDescendants = true) { liveRegion = LiveRegionMode.Polite },
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(
            text = note.title,
            modifier = Modifier.semantics { heading() },
            style = look.text.title,
            textAlign = TextAlign.Center,
        )
        Text(
            text = note.text,
            modifier = Modifier.padding(top = 8.dp),
            color = look.roles.pageMuted.color,
            textAlign = TextAlign.Center,
        )
    }
}

@Composable
private fun BusyBar() {
    val roles = LocalLook.current.roles
    LinearProgressIndicator(
        modifier = Modifier.width(200.dp).clip(CircleShape).semantics { contentDescription = "Connecting" },
        color = roles.lit.color,
        trackColor = roles.rest.color,
    )
}

@Composable
private fun CodeToCompare(
    code: String,
    hint: String,
) {
    val look = LocalLook.current
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .clip(look.round)
                .background(look.roles.card.color)
                .padding(16.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(code, style = look.text.code)
        Hint(hint, Modifier.padding(top = 2.dp), TextAlign.Center)
    }
}

/** [isMain]: nothing else on the page connects, so this button is the strong one. */
@Composable
private fun PasswordQuestion(
    label: String,
    isMain: Boolean,
    onConnect: (String?) -> Unit,
) {
    val roles = LocalLook.current.roles
    // Not "saveable": a password must not get into the state that Android keeps for the app.
    var password by remember { mutableStateOf("") }
    val connect = {
        if (password.isNotEmpty()) onConnect(password)
        password = ""
    }
    Labelled(label, color = roles.pageMuted) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            PasswordField(label, password, { password = it }, roles.card, Modifier.weight(1f), onDone = connect)
            AppButton("Connect", connect, kind = if (isMain) ButtonKind.MAIN else ButtonKind.PAGE)
        }
    }
}
