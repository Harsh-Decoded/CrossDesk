package com.crossdesk.android.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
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

private val BETWEEN_GROUPS = 18.dp

/** A page with its title and a button back. */
@Composable
fun Page(
    title: String,
    onBack: () -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    Column(Modifier.fillMaxSize()) {
        PageTop(title, onBack)
        PageContent(content)
    }
}

/** A page with so many groups that Android only draws the ones in sight. */
@Composable
fun LongPage(
    title: String,
    onBack: () -> Unit,
    groups: LazyListScope.() -> Unit,
) {
    Column(Modifier.fillMaxSize()) {
        PageTop(title, onBack)
        LazyColumn(
            modifier = Modifier.fillMaxSize().unreachableBehindASheet(),
            contentPadding = aroundPage(),
            verticalArrangement = Arrangement.spacedBy(BETWEEN_GROUPS),
            content = groups,
        )
    }
}

@Composable
private fun PageTop(
    title: String,
    onBack: () -> Unit,
) {
    val room = LocalRoom.current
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
fun PageContent(content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier =
            Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .unreachableBehindASheet()
                .padding(aroundPage()),
        verticalArrangement = Arrangement.spacedBy(BETWEEN_GROUPS),
        content = content,
    )
}

@Composable
private fun aroundPage(): PaddingValues {
    val room = LocalRoom.current
    return room.sides(top = 12.dp, bottom = room.bottom(24.dp))
}
