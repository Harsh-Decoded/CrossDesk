package com.crossdesk.android

/** Whether the app is on the screen. Android can start a new page before it stops the old one, so they are counted. */
class VisiblePages(
    private val tell: (Boolean) -> Unit,
) {
    private var count = 0

    fun started() {
        count++
        tell(true)
    }

    /** A page that is only built again, for example because the phone was turned, leaves no gap. */
    fun stopped(isBuiltAgain: Boolean) {
        count--
        if (count == 0 && !isBuiltAgain) tell(false)
    }
}
