package com.crossdesk.android.viewer

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** How touches on the phone become mouse actions on the remote computer. */
enum class InputMode(
    val label: String,
    val hint: String,
) {
    /** Like a laptop touchpad: the finger moves a cursor, a tap clicks where the cursor is. */
    MOUSE("Mouse", "Drag to move the pointer, tap to click"),

    /** The finger is the mouse: a tap clicks exactly where it lands. */
    TOUCH("Touch", "Tap exactly where you want to click"),
}

/** The mode as it was last chosen, in the settings or during a session. */
class InputModeChoice(
    first: InputMode,
    private val save: (InputMode) -> Unit,
) {
    private val _mode = MutableStateFlow(first)
    val mode: StateFlow<InputMode> = _mode.asStateFlow()

    fun choose(mode: InputMode) {
        _mode.value = mode
        save(mode)
    }
}
