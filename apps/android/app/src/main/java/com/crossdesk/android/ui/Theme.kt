package com.crossdesk.android.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color

enum class ThemeChoice { SYSTEM, LIGHT, DARK }

/** Same palette as the desktop app. Amber means only one thing: someone is connected. */
object CrossDeskColors {
    val Live = Color(0xFFF4B000)
    val OnLive = Color(0xFF1A2233)
    val RemoteBackground = Color(0xFF0D1320)
    val Toolbar = Color(0xFF151C2B)
    val OnToolbar = Color(0xFFE8ECF1)
    val OnToolbarSoft = Color(0xFFA9B3C2)
    val Danger = Color(0xFFFF8A80)
}

private val LightColors =
    lightColorScheme(
        primary = Color(0xFF1A2233),
        onPrimary = Color.White,
        secondaryContainer = Color(0xFFDDE3EC),
        onSecondaryContainer = Color(0xFF1A2233),
        background = Color(0xFFEDF0F3),
        surface = Color(0xFFFFFFFF),
        surfaceContainer = Color(0xFFFFFFFF),
        onSurface = Color(0xFF1A2233),
        onSurfaceVariant = Color(0xFF4E5A6E),
        outline = Color(0xFFB7C0CC),
        outlineVariant = Color(0xFFD5DBE3),
        error = Color(0xFFB3261E),
    )

private val DarkColors =
    darkColorScheme(
        primary = Color(0xFFE6EAF0),
        onPrimary = Color(0xFF10141F),
        secondaryContainer = Color(0xFF2B3650),
        onSecondaryContainer = Color(0xFFE6EAF0),
        background = Color(0xFF0F1420),
        surface = Color(0xFF171E2C),
        surfaceContainer = Color(0xFF131926),
        onSurface = Color(0xFFE6EAF0),
        onSurfaceVariant = Color(0xFF9AA6B8),
        outline = Color(0xFF3A4660),
        outlineVariant = Color(0xFF273043),
        error = Color(0xFFFF8A80),
    )

@Composable
fun CrossDeskTheme(
    choice: ThemeChoice,
    content: @Composable () -> Unit,
) {
    val dark =
        when (choice) {
            ThemeChoice.SYSTEM -> isSystemInDarkTheme()
            ThemeChoice.LIGHT -> false
            ThemeChoice.DARK -> true
        }
    MaterialTheme(colorScheme = if (dark) DarkColors else LightColors, content = content)
}
