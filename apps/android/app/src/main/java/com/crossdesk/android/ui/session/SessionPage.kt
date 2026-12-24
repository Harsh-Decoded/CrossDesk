package com.crossdesk.android.ui.session

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.viewer.LiveSession
import uniffi.crossdesk_ffi.FileRow
import uniffi.crossdesk_ffi.Rights

private const val NO_BREAK = '\u00A0'

class SessionActions(
    val onDisconnect: () -> Unit,
    val onShowPeople: () -> Unit,
    val onMore: () -> Unit,
    /** The button of a line about files. */
    val onFile: (FileRow) -> Unit,
)

/** What both layouts of a session draw: upright, and sideways. */
class SessionParts(
    val name: String,
    /** "Code 418 902" */
    val codeText: String,
    /** How many people are connected to this phone meanwhile. */
    val peopleHere: Int,
    val phoneButtons: List<Tool>,
    val tools: List<Tool>,
    val actions: SessionActions,
    val picture: @Composable (Modifier) -> Unit,
    /** Nothing, while they are closed. */
    val extraKeys: (@Composable () -> Unit)?,
)

/** A line never ends in the middle of the code. */
fun codeText(
    live: LiveSession,
    rights: Rights,
) = (if (rights.control) "Code " else "Only watching, code ") + live.code.replace(' ', NO_BREAK)

/** The screen of the other device, with the tools around it. */
@Composable
fun SessionPage(
    live: LiveSession,
    peopleHere: Int,
    actions: SessionActions,
    video: VideoView,
) {
    val state by live.tools.collectAsState()
    val view by live.input.state.collectAsState()
    val files by live.files.lines.collectAsState()
    var isTyping by remember { mutableStateOf(false) }
    val canControl = state.rights.control
    val showsKeys = state.showsKeys && canControl && !live.remote.isPhone
    val parts =
        SessionParts(
            name = live.remote.name,
            codeText = codeText(live, state.rights),
            peopleHere = peopleHere,
            phoneButtons = phoneButtons(live, state),
            tools = tools(live, state, view, onKeyboard = { isTyping = !isTyping }, onMore = actions.onMore),
            actions = actions,
            picture = { modifier ->
                Box(modifier) {
                    RemotePicture(live, canControl, video, Modifier.fillMaxSize())
                    FilePanel(files, actions.onFile, live.files::close, Modifier.align(Alignment.BottomEnd))
                }
            },
            extraKeys = if (showsKeys) ({ ExtraKeys(live.keys) }) else null,
        )
    val room = LocalRoom.current
    // The keyboard can also be closed with "Back".
    LaunchedEffect(room.hasKeyboard) { if (!room.hasKeyboard) isTyping = false }

    Box(Modifier.fillMaxSize()) {
        if (room.isSideways) SidewaysSession(parts) else UprightSession(parts)
        if (isTyping && canControl) KeyboardCatcher(live.keys, live::send)
    }
}
