package com.crossdesk.android.ui.session

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.parts.InFrame
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.TALL
import com.crossdesk.android.ui.parts.unreachableBehindASheet

/** With text of the usual size. */
private val TOOLS_WIDTH = 88.dp
private val AROUND = 6.dp
private val GAP = 2.dp

/** The tools go to the side, so that a wide screen gets the full height. */
@Composable
fun SidewaysSession(parts: SessionParts) {
    val frame = LocalLook.current.roles.frame
    val edges = LocalRoom.current.edges
    Row(
        Modifier
            .fillMaxSize()
            .background(frame.bg.color)
            // A session hides the bars, but Android brings them back while the keyboard is open.
            .padding(start = edges.left, top = edges.top, bottom = edges.bottom)
            .unreachableBehindASheet(),
    ) {
        Column(Modifier.weight(1f)) {
            parts.picture(Modifier.weight(1f).fillMaxWidth())
            parts.extraKeys?.let { keys -> InFrame { keys() } }
        }
        CompositionLocalProvider(LocalContentColor provides frame.ink.color) {
            ToolColumn(parts, Modifier.padding(end = edges.right))
        }
    }
}

/** The buttons share the height. If there is too little of it, they scroll. Large text makes it wider. */
@Composable
private fun ToolColumn(
    parts: SessionParts,
    modifier: Modifier,
) {
    val disconnect = Tool("Disconnect", AppIcon.CLOSE, isMain = true, onClick = parts.actions.onDisconnect)
    val others = parts.phoneButtons + parts.tools
    val width = max(TOOLS_WIDTH, widestName(others + disconnect) + (BESIDE_A_NAME + AROUND) * 2)
    BoxWithConstraints(modifier.width(width).fillMaxHeight()) {
        val share = shareOf(maxHeight, 1 + others.size, parts.peopleHere > 0)
        val button = @Composable { tool: Tool ->
            ToolButton(tool, Modifier.fillMaxWidth().heightIn(min = share), isSlim = true)
        }
        Column(
            modifier =
                Modifier
                    .verticalScroll(rememberScrollState())
                    .unreachableBehindASheet()
                    .padding(AROUND),
            verticalArrangement = Arrangement.spacedBy(GAP),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            button(disconnect)
            PeopleHere(parts.peopleHere, parts.actions.onShowPeople)
            others.forEach { button(it) }
        }
    }
}

private fun shareOf(
    height: Dp,
    buttons: Int,
    showsPeople: Boolean,
): Dp {
    val people = if (showsPeople) TALL + GAP else 0.dp
    return (height - AROUND * 2 - people - GAP * (buttons - 1)) / buttons
}
