package com.crossdesk.android.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

/** Same palette as the desktop app. Amber means only one thing: someone is connected. */
object CrossDeskColors {
    val Paper = Color(0xFFEDF0F3)
    val Panel = Color(0xFFFFFFFF)
    val Ink = Color(0xFF1A2233)
    val InkSoft = Color(0xFF4E5A6E)
    val Line = Color(0xFFD5DBE3)
    val Live = Color(0xFFF4B000)
    val Danger = Color(0xFFB3261E)
}

@Composable
fun CrossDeskTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme =
            lightColorScheme(
                primary = CrossDeskColors.Ink,
                onPrimary = Color.White,
                background = CrossDeskColors.Paper,
                surface = CrossDeskColors.Panel,
                onSurface = CrossDeskColors.Ink,
                onSurfaceVariant = CrossDeskColors.InkSoft,
                outline = CrossDeskColors.Line,
                error = CrossDeskColors.Danger,
            ),
        content = content,
    )
}
