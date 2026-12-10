package com.crossdesk.android.ui.session

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.unit.dp
import com.crossdesk.android.viewer.ViewPoint

private const val OUTLINE_DP = 1.5f

/** Arrow outline, tip at (0, 0), in dp. */
private val ARROW = listOf(0f to 0f, 0f to 17f, 4.5f to 13f, 7.5f to 19.5f, 10f to 18.5f, 7f to 12f, 12.5f to 12f)

/** A mouse pointer drawn where the remote cursor is, for touchpad-style control. */
@Composable
fun CursorOverlay(at: ViewPoint) {
    Canvas(modifier = Modifier.fillMaxSize()) {
        val unit = 1.dp.toPx()
        val arrow =
            Path().apply {
                ARROW.forEachIndexed { index, (x, y) ->
                    if (index == 0) moveTo(x * unit, y * unit) else lineTo(x * unit, y * unit)
                }
                close()
            }
        translate(at.x, at.y) {
            drawPath(arrow, Color.White)
            drawPath(arrow, Color.Black, style = Stroke(width = unit * OUTLINE_DP))
        }
    }
}
