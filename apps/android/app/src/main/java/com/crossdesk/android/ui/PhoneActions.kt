package com.crossdesk.android.ui

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.luminance
import com.crossdesk.android.look.color
import kotlinx.coroutines.flow.StateFlow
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

    /** Lets the person switch the notices of this app on again. */
    fun allowNotices()

    /** Android's own page about this app, with its permissions. */
    fun openAppSettings()

    fun openWebPage(address: String)

    /** Opens Android's list of files. What is chosen there goes to [device]. */
    fun chooseFiles(device: String)

    /** Opens a folder of the downloads, "Download/CrossDesk", in the app that shows files. */
    fun showFolder(folder: String)

    fun showBars(bars: SystemBars)

    /** The app stays open, but another one is in front. */
    fun goToBackground()

    /** While the question of someone who wants to connect is open, no other app may lie over it. */
    fun protectQuestion(isOpen: Boolean)

    /** A touch did nothing, because another app lies over the question. */
    val isQuestionCovered: StateFlow<Boolean>
}

val LocalPhone = staticCompositionLocalOf<PhoneActions> { error("CrossDeskApp gets the phone from its activity") }
