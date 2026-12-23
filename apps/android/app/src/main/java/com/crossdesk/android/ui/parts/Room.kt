package com.crossdesk.android.ui.parts

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.max

private val LEAST_SIDE = 12.dp
private val WIDEST_PAGE = 600.dp

/** What the system covers at each side: the status bar, a camera, the line for gestures. */
@Immutable
data class Edges(
    val left: Dp = 0.dp,
    val top: Dp = 0.dp,
    val right: Dp = 0.dp,
    val bottom: Dp = 0.dp,
)

/** The screen, and how much of it a page can use. */
@Immutable
data class Room(
    val width: Dp,
    val height: Dp,
    val edges: Edges = Edges(),
    /** The keyboard is open. [height] is still the one of the whole screen. */
    val hasKeyboard: Boolean = false,
) {
    val isSideways get() = width > height

    /** The top of a page, below the status bar. */
    val top get() = edges.top + 8.dp

    /** The space below the last thing on the screen: [least], or more if the system needs it. */
    fun bottom(least: Dp) = if (edges.bottom > 0.dp) max(least, edges.bottom + 6.dp) else least

    /** The space beside a page. On a wide screen lines would get too long to read. */
    fun sides(
        top: Dp = 0.dp,
        bottom: Dp = 0.dp,
        least: Dp = LEAST_SIDE,
        widest: Dp = WIDEST_PAGE,
    ): PaddingValues {
        val spare = (width - widest) / 2
        return PaddingValues(
            start = max(least + edges.left, spare),
            top = top,
            end = max(least + edges.right, spare),
            bottom = bottom,
        )
    }
}

val LocalRoom = staticCompositionLocalOf<Room> { error("CrossDeskApp measures the screen") }
