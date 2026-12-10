package com.crossdesk.android.viewer

/** How touches on the phone become mouse actions on the remote computer. */
enum class InputMode {
    /** Like a laptop touchpad: the finger moves a cursor, a tap clicks where the cursor is. */
    MOUSE,

    /** The finger is the mouse: a tap clicks exactly where it lands. */
    TOUCH,
}
