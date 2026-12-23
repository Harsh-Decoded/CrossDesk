package com.crossdesk.android

import android.os.Build
import android.view.MotionEvent
import android.view.Window
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * While someone asks to connect, no other app may lie over the question: it could hide who asks, or say
 * something else beside "Allow".
 */
class QuestionGuard(
    private val window: Window,
) {
    private val touches = CoveredTouches()
    private var isOpen = false
    private val _isCovered = MutableStateFlow(false)

    /** A touch was refused. Without a word about it, the buttons would seem to be broken. */
    val isCovered: StateFlow<Boolean> = _isCovered.asStateFlow()

    fun protect(isOpen: Boolean) {
        this.isOpen = isOpen
        _isCovered.value = false
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) window.setHideOverlayWindows(isOpen)
    }

    /** The touch [event] may not reach the question. */
    fun refuses(event: MotionEvent): Boolean {
        val isCovered = touches.isCovered(event.actionMasked, event.flags)
        if (isOpen) _isCovered.value = isCovered
        return isOpen && isCovered
    }
}

/** Android marks a touch if a window of another app lies over ours, at the finger or beside it. */
class CoveredTouches {
    private var isCovered = false

    /** Once a touch was covered, it stays so until the next finger comes down. */
    fun isCovered(
        action: Int,
        flags: Int,
    ): Boolean {
        val isMarked = flags and (MotionEvent.FLAG_WINDOW_IS_OBSCURED or MotionEvent.FLAG_WINDOW_IS_PARTIALLY_OBSCURED) != 0
        isCovered = isMarked || (isCovered && action != MotionEvent.ACTION_DOWN)
        return isCovered
    }
}
