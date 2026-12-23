package com.crossdesk.android.host

/** What only the accessibility service can do on this phone. */
interface PhoneHands {
    /** The screen as it is held now. */
    fun screen(): ScreenSize

    /** A finger that goes along [points]. */
    fun stroke(
        points: List<ScreenPoint>,
        durationMs: Long,
    )

    /** Back, Home and the like: one of the global actions of Android's accessibility service. */
    fun press(phoneButton: Int)

    /** Changes the text in the field that has the focus. */
    fun editFocusedText(change: (String) -> String)

    fun pressEnter()
}
