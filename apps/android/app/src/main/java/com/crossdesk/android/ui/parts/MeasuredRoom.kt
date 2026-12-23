package com.crossdesk.android.ui.parts

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.ime
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.dp

/** Measures the screen for [content], and keeps it above the keyboard. */
@Composable
fun MeasuredRoom(content: @Composable (Room) -> Unit) {
    val covered = WindowInsets.systemBars.union(WindowInsets.displayCutout)
    val keyboard = WindowInsets.ime
    val direction = LocalLayoutDirection.current
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val room =
            with(LocalDensity.current) {
                val hasKeyboard = keyboard.getBottom(this) > 0
                Room(
                    width = maxWidth,
                    height = maxHeight,
                    edges =
                        Edges(
                            left = covered.getLeft(this, direction).toDp(),
                            top = covered.getTop(this).toDp(),
                            right = covered.getRight(this, direction).toDp(),
                            // The keyboard lies over the navigation bar.
                            bottom = if (hasKeyboard) 0.dp else covered.getBottom(this).toDp(),
                        ),
                    hasKeyboard = hasKeyboard,
                )
            }
        Box(Modifier.imePadding()) { content(room) }
    }
}
