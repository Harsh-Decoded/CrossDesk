package com.crossdesk.android.look

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private const val GRID = 20f
private const val USUAL_STROKE = 1.5f

/** Line drawings on a grid of 20 by 20, the same as in docs/design/src/parts.py. */
enum class AppIcon(
    data: String,
) {
    BACK("M13.5 4.5L7 10l6.5 5.5z"),
    CLOSE("M5 5l10 10M15 5L5 15"),
    DOWN("M5 8l5 5l5-5"),
    FULL("M3 7V3h4M13 3h4v4M17 13v4h-4M7 17H3v-4"),
    HELP(
        "M10 2.5a7.5 7.5 0 1 0 0 15a7.5 7.5 0 0 0 0-15zM7.8 8a2.2 2.2 0 1 1 3.3 1.9c-.8 .5-1.1 .9-1.1 1.7M10 14h.01",
    ),
    HOME("M10 4a6 6 0 1 0 0 12a6 6 0 0 0 0-12z"),
    KEYBOARD("M2 5.5h16v9H2zM5.5 8.7h.01M8.5 8.7h.01M11.5 8.7h.01M14.5 8.7h.01M6.5 11.7h7"),
    LEFT("M12 5l-5 5l5 5"),
    MORE("M4.5 10h.01M10 10h.01M15.5 10h.01"),
    MOUSE("M5 3l10 6.5l-4.4 1l2.4 4.7l-2 1l-2.4-4.7L5 14.5z"),
    RECENT("M4.5 4.5h11v11h-11z"),
    RIGHT("M8 5l5 5l-5 5"),
    SEARCH("M8.7 3.5a5.2 5.2 0 1 0 0 10.4a5.2 5.2 0 0 0 0-10.4zM12.6 12.6l4 4"),
    SLIDERS(
        "M3 6h7M15.5 6h1.5M3 14h1.5M10 14h7M13 3.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 0 0 0-5z" +
            "M7 11.5a2.5 2.5 0 1 0 0 5a2.5 2.5 0 0 0 0-5z",
    ),
    SMALL("M7 3v4H3M17 7h-4V3M13 17v-4h4M3 13h4v4"),
    SPECIAL(
        "M7 7h6v6H7zM7 7V5a2 2 0 1 0-2 2zM13 7h2a2 2 0 1 0-2-2zM13 13v2a2 2 0 1 0 2-2zM7 13H5a2 2 0 1 0 2 2z",
    ),
    TICK("M4.5 10.5l3.5 3.5l7.5-8"),
    UP("M5 12l5-5l5 5"),
    WARNING("M10 2.5a7.5 7.5 0 1 0 0 15a7.5 7.5 0 0 0 0-15zM10 6v5M10 13.8h.01"),
    ;

    val path: Path by lazy { PathParser().parsePathString(data).toPath() }
}

/** Draws an icon. It says nothing to a screen reader: the button around it has the name. */
@Composable
fun Icon(
    icon: AppIcon,
    size: Dp,
    modifier: Modifier = Modifier,
    tint: Color = LocalContentColor.current,
    stroke: Float = USUAL_STROKE,
) {
    Canvas(modifier.size(size)) {
        scale(this.size.width / GRID, pivot = Offset.Zero) {
            drawPath(icon.path, tint, style = Stroke(stroke, cap = StrokeCap.Round, join = StrokeJoin.Round))
        }
    }
}

/** For lines that start a row: they are a bit bolder in the design. */
const val BOLDER = 1.6f

val ICON_IN_A_BUTTON = 24.dp
