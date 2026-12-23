package com.crossdesk.android.ui.session

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.Icon
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import uniffi.crossdesk_ffi.ArgbColor

/** One button of a session: always a picture with its name below it. */
class Tool(
    val name: String,
    val icon: AppIcon,
    /** For a tool that is on or off. */
    val isOn: Boolean? = null,
    /** The strong one. */
    val isMain: Boolean = false,
    val onClick: () -> Unit,
)

private const val DOTS_STROKE = 2.8f
private const val TOOL_STROKE = 1.5f

/** The space between the name of a tool and the side of its button. */
val BESIDE_A_NAME = 2.dp

/** How much room the names of [tools] need. It depends on the text size of the phone. */
@Composable
fun widestName(tools: List<Tool>): Dp {
    val measurer = rememberTextMeasurer()
    val style = LocalLook.current.text.tiny
    val widest = tools.maxOfOrNull { measurer.measure(it.name, style).size.width } ?: 0
    return with(LocalDensity.current) { widest.toDp() }
}

/** [isSlim]: at the side of the picture, where the height is short. */
@Composable
fun ToolButton(
    tool: Tool,
    modifier: Modifier = Modifier,
    isSlim: Boolean = false,
) {
    val look = LocalLook.current
    val frame = look.roles.frame
    val ground: ArgbColor? =
        when {
            tool.isMain -> frame.main
            tool.isOn == true -> frame.picked
            else -> null
        }
    val ink = if (tool.isMain) frame.onMain else frame.ink
    val isOnText = tool.isOn?.let { if (it) "On" else "Off" }
    Column(
        modifier =
            modifier
                .clip(look.round)
                .then(if (ground == null) Modifier else Modifier.background(ground.color))
                .clickable(role = Role.Button, onClick = tool.onClick)
                .then(if (isOnText == null) Modifier else Modifier.semantics { stateDescription = isOnText })
                .defaultMinSize(minHeight = if (isSlim) 44.dp else 56.dp)
                .padding(horizontal = BESIDE_A_NAME, vertical = if (isSlim) 2.dp else 6.dp),
        verticalArrangement = Arrangement.spacedBy(if (isSlim) 2.dp else 4.dp, Alignment.CenterVertically),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        CompositionLocalProvider(LocalContentColor provides ink.color) {
            Icon(
                icon = tool.icon,
                size = if (isSlim) 20.dp else 22.dp,
                stroke = if (tool.icon == AppIcon.MORE) DOTS_STROKE else TOOL_STROKE,
            )
            Text(tool.name, style = look.text.tiny, maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
    }
}
