package com.crossdesk.android.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color

/** A page with its title and a button back. */
@Composable
fun Page(
    title: String,
    onBack: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    val room = LocalRoom.current
    Column(Modifier.fillMaxSize()) {
        InFrame {
            Row(
                modifier = Modifier.padding(room.sides(top = room.top, bottom = 4.dp)),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                BackButton(onBack, Modifier.offset(x = (-4).dp))
                Text(
                    text = title,
                    modifier = Modifier.weight(1f).semantics { heading() },
                    style = LocalLook.current.text.title,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
        PageContent(content = content)
    }
}

/** The top of the screen, in the colours of the frame. It reaches behind the status bar. */
@Composable
fun InFrame(content: @Composable ColumnScope.() -> Unit) {
    val frame = LocalLook.current.roles.frame
    Column(Modifier.fillMaxWidth().background(frame.bg.color)) {
        CompositionLocalProvider(LocalContentColor provides frame.ink.color) { content() }
    }
}

/** What scrolls below the title. */
@Composable
fun PageContent(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val room = LocalRoom.current
    Column(
        modifier =
            modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .unreachableBehindASheet()
                .padding(room.sides(top = 12.dp, bottom = room.bottom(24.dp))),
        verticalArrangement = Arrangement.spacedBy(18.dp),
        content = content,
    )
}
