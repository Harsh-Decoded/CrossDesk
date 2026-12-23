package com.crossdesk.android.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.paneTitle
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color

private val SCRIM = Color(0x80141617)
private val WIDEST_SHEET = 390.dp

/** A phone that is not held sideways is never as wide as this. */
private val WIDE_WINDOW = 600.dp
private const val HIGHEST_SHEET = 0.92f

/** A sheet lies over the page, so nothing behind it can be reached. */
val LocalIsBehindASheet = compositionLocalOf { false }

/** Goes on whatever holds buttons and fields, also inside something that scrolls. */
fun Modifier.unreachableBehindASheet(): Modifier =
    composed {
        val isBehind = LocalIsBehindASheet.current
        focusProperties { canFocus = !isBehind }
    }

/**
 * A panel that slides up from below. It is as wide as a phone, and lies at the right side of a wider
 * window. [title] is what a screen reader says when it opens.
 */
@Composable
fun Sheet(
    title: String,
    content: @Composable ColumnScope.() -> Unit,
) {
    val look = LocalLook.current
    val room = LocalRoom.current
    val widest = if (room.width > WIDE_WINDOW) WIDEST_SHEET + room.edges.right else Dp.Unspecified
    Box(
        // Keeps taps away from the page behind it.
        modifier = Modifier.fillMaxSize().background(SCRIM).pointerInput(Unit) { detectTapGestures { } },
        contentAlignment = Alignment.BottomEnd,
    ) {
        Column(
            modifier =
                Modifier
                    .widthIn(max = widest)
                    .fillMaxWidth()
                    .heightIn(max = room.height * HIGHEST_SHEET)
                    .clip(look.sheetRound)
                    .background(look.roles.sheet.color)
                    .semantics { paneTitle = title }
                    .verticalScroll(rememberScrollState())
                    .padding(start = 20.dp, top = 24.dp, end = 20.dp + room.edges.right, bottom = room.bottom(28.dp)),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            CompositionLocalProvider(LocalRowGround provides look.roles.group) { content() }
        }
    }
}

/** The title of a sheet. It gets the focus first, so that no button is pressed by accident. */
@Composable
fun SheetTitle(
    title: String,
    hint: String? = null,
) {
    val focus = remember { FocusRequester() }
    Column {
        Text(
            text = title,
            modifier = Modifier.focusRequester(focus).focusable().semantics { heading() },
            style = LocalLook.current.text.title,
        )
        if (hint != null) Hint(hint, Modifier.padding(top = 4.dp))
    }
    LaunchedEffect(title) { focus.requestFocus() }
}
