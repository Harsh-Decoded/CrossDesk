package com.crossdesk.android.ui.parts

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color

@Composable
fun Hint(
    text: String,
    modifier: Modifier = Modifier,
    textAlign: TextAlign? = null,
) {
    val look = LocalLook.current
    Text(text, modifier = modifier, color = look.roles.muted.color, style = look.text.small, textAlign = textAlign)
}

/** What went wrong. A screen reader says it at once. */
@Composable
fun Problem(
    text: String,
    modifier: Modifier = Modifier,
) {
    val look = LocalLook.current
    Text(
        text = text,
        modifier = modifier.semantics { liveRegion = LiveRegionMode.Assertive },
        color = look.roles.danger.color,
        style = look.text.small,
    )
}

/** Rows about one thing, with a title above them. */
@Composable
fun Section(
    title: String,
    content: @Composable () -> Unit,
) {
    val look = LocalLook.current
    Column {
        Text(
            text = title,
            modifier = Modifier.padding(start = 16.dp, end = 16.dp, bottom = 8.dp).semantics { heading() },
            color = look.roles.pageMuted.color,
            style = look.text.section,
        )
        content()
    }
}

/** A sentence on the page itself. */
@Composable
fun PageNote(text: String) {
    Text(text, modifier = Modifier.padding(horizontal = 16.dp), color = LocalLook.current.roles.pageMuted.color)
}
