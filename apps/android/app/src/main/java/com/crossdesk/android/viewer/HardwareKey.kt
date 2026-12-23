package com.crossdesk.android.viewer

/** What Android says about a key of a real keyboard that goes down or up. */
class HardwareKey(
    /** Android's code of the key. */
    val code: Int,
    val isDown: Boolean,
    /** What the key types, or 0. */
    private val character: Int,
    private val isCtrlHeld: Boolean,
    private val isAltHeld: Boolean,
    private val isMetaHeld: Boolean,
) {
    /**
     * It types something, so it is not a shortcut like Ctrl+C. The Alt key on the right types too on many
     * keyboards, for example @ on a German one.
     */
    fun isText(isRightAltHeld: Boolean): Boolean {
        val isShortcut = isCtrlHeld || isMetaHeld || (isAltHeld && !isRightAltHeld)
        return !isShortcut && !Character.isISOControl(character)
    }
}
