package com.crossdesk.android.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.BOLDER
import com.crossdesk.android.look.ICON_IN_A_BUTTON
import com.crossdesk.android.look.Icon
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import uniffi.crossdesk_ffi.ArgbColor
import uniffi.crossdesk_ffi.Notice

/** What rows are drawn on. Nothing means a card. A sheet is white itself and needs another colour. */
val LocalRowGround = compositionLocalOf<ArgbColor?> { null }

/** Rows with a small gap between them, for settings and facts. */
@Composable
fun Rows(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(
        modifier = modifier.fillMaxWidth().clip(LocalLook.current.round),
        verticalArrangement = Arrangement.spacedBy(2.dp),
        content = content,
    )
}

/** Rows without a gap, for lists of devices and visits. */
@Composable
fun ListCard(content: @Composable ColumnScope.() -> Unit) {
    val look = LocalLook.current
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .clip(look.round)
                .background(look.roles.card.color)
                .padding(vertical = 4.dp),
        content = content,
    )
}

/** One row. With [onClick] all of it is a button. [end] is beside the words, or below them if there is no room. */
@Composable
fun ListRow(
    modifier: Modifier = Modifier,
    height: Dp = 56.dp,
    padding: PaddingValues = PaddingValues(horizontal = 16.dp, vertical = 8.dp),
    gap: Dp = 14.dp,
    onClick: (() -> Unit)? = null,
    end: (@Composable () -> Unit)? = null,
    content: @Composable RowScope.() -> Unit,
) {
    val ground = LocalRowGround.current ?: LocalLook.current.roles.card
    val words =
        @Composable {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(gap),
                verticalAlignment = Alignment.CenterVertically,
                content = content,
            )
        }
    Box(
        modifier =
            Modifier
                .fillMaxWidth()
                .background(ground.color)
                .then(modifier)
                .then(if (onClick == null) Modifier else Modifier.clickable(role = Role.Button, onClick = onClick))
                .heightIn(min = height)
                .padding(padding),
        contentAlignment = Alignment.CenterStart,
    ) {
        if (end == null) words() else BesideOrBelow(gap, words, end)
    }
}

/** What a row is about: a title and, if it helps, a line below it. */
@Composable
fun RowScope.RowWords(
    title: String,
    hint: String? = null,
    problem: String? = null,
) {
    Column(modifier = Modifier.weight(1f)) {
        Text(title)
        if (hint != null) Hint(hint)
        if (problem != null) Problem(problem)
    }
}

/** Something is in the way of what the person just did. A screen reader says it at once. */
@Composable
fun Warning(notice: Notice) {
    Rows { WarningRow(notice) }
}

/** The same between other rows, below the one it is about. */
@Composable
fun WarningRow(notice: Notice) {
    ListRow(modifier = Modifier.semantics { liveRegion = LiveRegionMode.Assertive }) {
        Icon(AppIcon.WARNING, ICON_IN_A_BUTTON, tint = LocalLook.current.roles.danger.color, stroke = BOLDER)
        RowWords(notice.title, notice.text)
    }
}

/** Something that the person can put right, and the way to it. */
@Composable
fun NoticeRows(
    notice: Notice,
    onAction: () -> Unit,
) {
    Rows {
        ListRow { RowWords(notice.title, notice.text) }
        notice.action?.let { LinkRow(it, onAction) }
    }
}

/** The value of a row, at its end. */
@Composable
fun RowValue(text: String) {
    Text(
        text = text,
        modifier = Modifier.halfAtMost(),
        color = LocalLook.current.roles.muted.color,
        textAlign = TextAlign.End,
    )
}

/** As wide as it needs to be, but the title beside it keeps half of the row. */
private fun Modifier.halfAtMost() =
    layout { measurable, constraints ->
        val placeable = measurable.measure(constraints.copy(maxWidth = constraints.maxWidth / 2))
        layout(placeable.width, placeable.height) { placeable.placeRelative(0, 0) }
    }

/** A row that opens a page. */
@Composable
fun LinkRow(
    title: String,
    onClick: () -> Unit,
    hint: String? = null,
    value: String? = null,
) {
    ListRow(onClick = onClick) {
        RowWords(title, hint)
        if (value != null) RowValue(value)
        Icon(
            icon = AppIcon.RIGHT,
            size = 18.dp,
            // Closer to its neighbours than the other parts of a row.
            modifier = Modifier.width(8.dp).wrapContentWidth(unbounded = true),
            tint = LocalLook.current.roles.muted.color,
            stroke = BOLDER,
        )
    }
}
