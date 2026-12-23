package com.crossdesk.android.ui

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.luminance
import com.crossdesk.android.look.color
import uniffi.crossdesk_ffi.ArgbColor

/** How the status bar and the navigation bar have to look. Android draws what is in them. */
data class SystemBars(
    val isTopLight: Boolean,
    val isBottomLight: Boolean,
    val areHidden: Boolean,
)

private const val HALF = 0.5f

val ArgbColor.isLight get() = color.luminance() > HALF

/** What a page needs from Android itself. */
interface PhoneActions {
    fun copy(text: String)

    fun openAccessibilitySettings()

    fun openWebPage(address: String)

    fun showBars(bars: SystemBars)
}

val LocalPhone = staticCompositionLocalOf<PhoneActions> { error("CrossDeskApp gets the phone from its activity") }
