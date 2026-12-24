package com.crossdesk.android.ui.session

import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.BOLDER
import com.crossdesk.android.look.Icon
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.BesideOrBelow
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.Hint
import com.crossdesk.android.ui.parts.LOW
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.PictureButton
import com.crossdesk.android.ui.parts.WIDEST_SHEET
import com.crossdesk.android.ui.parts.WIDE_WINDOW
import com.crossdesk.android.ui.parts.mayBeCutOff
import com.crossdesk.android.ui.parts.unreachableBehindASheet
import uniffi.crossdesk_ffi.FileAction
import uniffi.crossdesk_ffi.FileRow

private val AROUND = 12.dp
private val BESIDE_THE_WORDS = 16.dp

/** The cross has room of its own on both sides. */
private val BESIDE_THE_CROSS = 4.dp
private val CROSS = 20.dp

private const val ALL_OF_IT = 100f

/** One line for each copy of files, over the lower edge of the picture. If there is too little room, they scroll. */
@Composable
fun FilePanel(
    lines: List<FileRow>,
    onButton: (FileRow) -> Unit,
    onClose: (FileRow) -> Unit,
    modifier: Modifier = Modifier,
) {
    if (lines.isEmpty()) return
    val look = LocalLook.current
    val room = LocalRoom.current
    val widest = if (room.isSideways || room.width > WIDE_WINDOW) WIDEST_SHEET else Dp.Unspecified
    Column(
        modifier =
            modifier
                .padding(AROUND)
                .widthIn(max = widest)
                .fillMaxWidth()
                .shadow(AROUND, look.round)
                .background(look.roles.sheet.color)
                // Keeps taps away from the picture behind it.
                .pointerInput(Unit) { detectTapGestures { } }
                .semantics { paneTitle = "Files" }
                .verticalScroll(rememberScrollState())
                .unreachableBehindASheet()
                .padding(vertical = AROUND),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        lines.forEach { row -> key(row.id) { FileLine(row, onButton, onClose) } }
    }
}

@Composable
private fun FileLine(
    row: FileRow,
    onButton: (FileRow) -> Unit,
    onClose: (FileRow) -> Unit,
) {
    Column(Modifier.padding(start = BESIDE_THE_WORDS)) {
        BesideOrBelow(
            gap = 12.dp,
            words = { NameAndNote(row) },
            end = { ButtonAndCross(row, onButton, onClose) },
            modifier = Modifier.fillMaxWidth().padding(end = if (row.busy) BESIDE_THE_WORDS else BESIDE_THE_CROSS),
        )
        if (row.busy) Progress(row, Modifier.padding(end = BESIDE_THE_WORDS))
    }
}

/** A screen reader says when files start, and how it ends. In between, it would say every percent. */
@Composable
private fun NameAndNote(row: FileRow) {
    val look = LocalLook.current
    val isNews = Modifier.semantics { liveRegion = LiveRegionMode.Polite }
    Column {
        Text(
            text = row.name,
            modifier = isNews.mayBeCutOff(),
            // In larger text, one line has no room for "Not all files arrived" on a small phone.
            maxLines = if (LocalDensity.current.fontScale > 1f) 2 else 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = row.note,
            modifier = if (row.busy) Modifier else isNews,
            color = (if (row.problem) look.roles.danger else look.roles.muted).color,
            style = look.text.small,
        )
    }
}

@Composable
private fun ButtonAndCross(
    row: FileRow,
    onButton: (FileRow) -> Unit,
    onClose: (FileRow) -> Unit,
) {
    // A line that can only be closed has the cross, and no button.
    val kind =
        when (row.action) {
            FileAction.PASTE, FileAction.SAVE -> ButtonKind.MAIN
            FileAction.CANCEL, FileAction.SHOW -> ButtonKind.PLAIN
            FileAction.CLOSE -> null
        }
    Row(
        horizontalArrangement = Arrangement.spacedBy(4.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (kind != null) AppButton(row.actionLabel, { onButton(row) }, kind = kind, height = LOW)
        if (!row.busy) {
            PictureButton("Close", { onClose(row) }, Modifier.size(LOW)) { Icon(AppIcon.CLOSE, CROSS, stroke = BOLDER) }
        }
    }
}

@Composable
private fun Progress(
    row: FileRow,
    modifier: Modifier,
) {
    val roles = LocalLook.current.roles
    Column(modifier) {
        LinearProgressIndicator(
            progress = { row.percent.toInt() / ALL_OF_IT },
            modifier = Modifier.fillMaxWidth().padding(top = 10.dp).semantics { contentDescription = row.name },
            color = roles.lit.color,
            trackColor = roles.rest.color,
            // One bar, without the gap and the dot that Material puts into it.
            gapSize = 0.dp,
            drawStopIndicator = { },
        )
        row.hint?.let { Hint(it, Modifier.padding(top = 8.dp)) }
    }
}
