package com.crossdesk.android.ui.session

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.unit.dp
import com.crossdesk.android.viewer.ViewPoint

/** The pointer of the design, with its tip at (0, 0). */
private val ARROW =
    listOf(0f to 0f, 0f to 19f, 4.6f to 14.7f, 7.8f to 22.3f, 11.4f to 20.8f, 8.2f to 13.3f, 14.6f to 13.3f)
private const val ARROW_UNIT_DP = 1.22f
private const val OUTLINE = 1.4f
private val OUTLINE_COLOR = Color(0xFF111111)

/** Where the mouse of the other computer is. Shown while the finger moves it like on a touchpad. */
@Composable
fun CursorOverlay(at: ViewPoint) {
    Canvas(modifier = Modifier.fillMaxSize()) {
        val unit = ARROW_UNIT_DP.dp.toPx()
        val arrow =
            Path().apply {
                ARROW.forEachIndexed { index, (x, y) ->
                    if (index == 0) moveTo(x * unit, y * unit) else lineTo(x * unit, y * unit)
                }
                close()
            }
        translate(at.x, at.y) {
            drawPath(arrow, Color.White)
            drawPath(arrow, OUTLINE_COLOR, style = Stroke(width = unit * OUTLINE, join = StrokeJoin.Round))
        }
    }
}
