package com.crossdesk.android.ui.parts

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color

/** A row with an on/off switch. The whole row can be tapped. */
@Composable
fun SwitchRow(
    title: String,
    isOn: Boolean,
    onChange: (Boolean) -> Unit,
    problem: String? = null,
    hint: String? = null,
) {
    ListRow(
        modifier = Modifier.toggleable(value = isOn, role = Role.Switch, onValueChange = onChange),
        height = 60.dp,
        padding = PaddingValues(start = 16.dp, top = 8.dp, end = 12.dp, bottom = 8.dp),
        gap = 16.dp,
    ) {
        RowWords(title, hint, problem)
        SwitchPicture(isOn)
    }
}

@Composable
private fun SwitchPicture(isOn: Boolean) {
    val roles = LocalLook.current.roles
    val track = if (isOn) roles.lit else roles.track
    val knob = if (isOn) roles.onLit else roles.knob
    Canvas(Modifier.size(width = 46.dp, height = 26.dp)) {
        val radius = size.height / 2
        val knobX = if (isOn) size.width - radius else radius
        drawRoundRect(track.color, cornerRadius = CornerRadius(radius))
        drawCircle(knob.color, radius = radius - 2.dp.toPx(), center = Offset(knobX, radius))
    }
}

/** One choice of several. Put them into a group with `selectableGroup`. */
@Composable
fun RadioRow(
    title: String,
    hint: String,
    isChosen: Boolean,
    onPick: () -> Unit,
) {
    ListRow(modifier = Modifier.selectable(selected = isChosen, role = Role.RadioButton, onClick = onPick)) {
        RowWords(title, hint)
        RadioPicture(isChosen)
    }
}

@Composable
private fun RadioPicture(isChosen: Boolean) {
    val roles = LocalLook.current.roles
    val color = (if (isChosen) roles.fill else roles.muted).color
    Canvas(Modifier.size(22.dp)) {
        val line = 1.dp.toPx()
        drawCircle(color, radius = (size.width - line) / 2, style = Stroke(line))
        if (isChosen) drawCircle(color, radius = 6.6.dp.toPx())
    }
}

/** A box to tick, with its words. A locked one ([onChange] is null) is always ticked. */
@Composable
fun CheckRow(
    text: String,
    isTicked: Boolean,
    onChange: ((Boolean) -> Unit)?,
) {
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .toggleable(value = isTicked, enabled = onChange != null, role = Role.Checkbox) { onChange?.invoke(it) }
                .heightIn(min = 44.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        TickBox(isTicked, isLocked = onChange == null)
        Text(text)
    }
}

@Composable
private fun TickBox(
    isTicked: Boolean,
    isLocked: Boolean,
) {
    val roles = LocalLook.current.roles
    val box = if (isLocked) roles.track.color.copy(alpha = LOCKED) else roles.fill.color
    val tick = (if (isLocked) roles.knob else roles.onFill).color
    Canvas(Modifier.size(22.dp)) {
        val corner = CornerRadius(3.dp.toPx())
        if (!isTicked) {
            val line = 1.dp.toPx()
            val inside = Size(size.width - line, size.height - line)
            drawRoundRect(roles.muted.color, Offset(line / 2, line / 2), inside, corner, style = Stroke(line))
            return@Canvas
        }
        drawRoundRect(box, cornerRadius = corner)
        scale(size.width / TICK_GRID, pivot = Offset.Zero) {
            drawPath(AppIcon.TICK.path, tick, style = Stroke(TICK_STROKE, cap = StrokeCap.Butt, join = StrokeJoin.Miter))
        }
    }
}

/** Faint, because it cannot be changed. */
private const val LOCKED = 0.4f
private const val TICK_GRID = 20f
private const val TICK_STROKE = 2.6f
