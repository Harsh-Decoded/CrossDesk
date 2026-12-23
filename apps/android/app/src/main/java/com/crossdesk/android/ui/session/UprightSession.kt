package com.crossdesk.android.ui.session

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.CountPicture
import com.crossdesk.android.look.Ground
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.BesideOrBelow
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.InFrame
import com.crossdesk.android.ui.parts.LOW
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.PictureButton
import com.crossdesk.android.ui.parts.unreachableBehindASheet

private val GAP = 10.dp
private val BESIDE_TOOLS = 12.dp
private val BETWEEN_TOOLS = 4.dp

/** The name above the picture, and the tools below it. */
@Composable
fun UprightSession(parts: SessionParts) {
    val room = LocalRoom.current
    Column(Modifier.fillMaxSize().unreachableBehindASheet()) {
        SessionHeader(parts)
        parts.picture(Modifier.weight(1f).fillMaxWidth())
        InFrame {
            Column(Modifier.padding(start = room.edges.left, end = room.edges.right, bottom = room.bottom(18.dp))) {
                parts.extraKeys?.invoke()
                if (parts.phoneButtons.isNotEmpty()) ToolRow(parts.phoneButtons)
                ToolRow(parts.tools)
            }
        }
    }
}

@Composable
private fun SessionHeader(parts: SessionParts) {
    val room = LocalRoom.current
    InFrame {
        BesideOrBelow(
            gap = GAP,
            words = { NameAndCode(parts) },
            end = {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(GAP),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    PeopleHere(parts.peopleHere, parts.actions.onShowPeople)
                    AppButton("Disconnect", parts.actions.onDisconnect, kind = ButtonKind.FRAME, height = LOW)
                }
            },
            modifier =
                Modifier.padding(
                    start = 16.dp + room.edges.left,
                    top = room.top,
                    end = 12.dp + room.edges.right,
                    bottom = 8.dp,
                ),
        )
    }
}

@Composable
private fun NameAndCode(parts: SessionParts) {
    val look = LocalLook.current
    Column {
        Text(
            text = parts.name,
            modifier = Modifier.semantics { heading() },
            style = look.text.deviceName,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
        Text(
            text = parts.codeText,
            // It also says when the person there takes the right to control away.
            modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
            color = look.roles.frame.muted.color,
            style = look.text.small,
        )
    }
}

/** The small amber screen that stays in sight while people are connected to this phone. */
@Composable
fun PeopleHere(
    count: Int,
    onShow: () -> Unit,
) {
    if (count == 0) return
    val isNews = Modifier.semantics { liveRegion = LiveRegionMode.Polite }
    PictureButton("$count connected to this phone", onShow, isNews) { CountPicture(count, 28.dp, ground = Ground.FRAME) }
}

/** All tools in one row. In large text their names need more room, so then there are two rows. */
@Composable
private fun ToolRow(tools: List<Tool>) {
    val room = LocalRoom.current
    val all = room.width - room.edges.left - room.edges.right - BESIDE_TOOLS * 2 + BETWEEN_TOOLS
    val needed = widestName(tools) + BESIDE_A_NAME * 2 + BETWEEN_TOOLS
    val inARow = if (needed * tools.size <= all) tools.size else (tools.size + 1) / 2
    tools.chunked(inARow).forEach { row ->
        Row(
            modifier = Modifier.fillMaxWidth().padding(start = BESIDE_TOOLS, top = 6.dp, end = BESIDE_TOOLS),
            horizontalArrangement = Arrangement.spacedBy(BETWEEN_TOOLS),
        ) {
            row.forEach { ToolButton(it, Modifier.weight(1f)) }
        }
    }
}
