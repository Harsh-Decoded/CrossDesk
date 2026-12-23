package com.crossdesk.android.viewer

import uniffi.crossdesk_ffi.FfiInputEvent

/** What is typed on this phone, on its own keyboard or on a real one. */
class Typing(
    private val keys: SpecialKeys,
    private val send: (FfiInputEvent) -> Unit,
) {
    /** Keys of a real keyboard that are down now. */
    private val pressed = mutableSetOf<Int>()

    fun type(text: String) {
        // Not Char by Char: an emoji is two of them, and half an emoji cannot be sent.
        text.codePoints().forEach { typeOne(String(Character.toChars(it))) }
    }

    private fun typeOne(character: String) {
        val evdev = character.singleOrNull()?.let(KeyMap::charToEvdev)
        when {
            character == "\n" -> keys.press(KeyMap.ENTER)
            keys.hasHeldModifiers && evdev != null -> keys.press(evdev)
            else -> send(FfiInputEvent.Text(character))
        }
    }

    fun backspace() = keys.press(KeyMap.BACKSPACE)

    /**
     * A key of a real keyboard goes down or up. The answer is no if this is nothing for the other device now.
     * Plain text is such a case: the text field makes it out of the keys, with accents and other scripts.
     */
    fun handle(key: HardwareKey): Boolean {
        val evdev = KeyMap.toEvdev(key.code) ?: return false
        return if (key.isDown) press(evdev, key) else release(evdev)
    }

    private fun press(
        evdev: Int,
        key: HardwareKey,
    ): Boolean {
        val isRightAltHeld = KeyMap.ALT_RIGHT in pressed && ModifierKey.ALT.evdev !in pressed
        if (key.isText(isRightAltHeld)) return false
        if (keys.hasHeldModifiers && !KeyMap.isModifier(evdev)) keys.press(evdev) else move(evdev, isDown = true)
        return true
    }

    /** What went down as a key also goes up as one, whatever is held by then. */
    private fun release(evdev: Int): Boolean {
        if (evdev !in pressed) return false
        move(evdev, isDown = false)
        return true
    }

    private fun move(
        evdev: Int,
        isDown: Boolean,
    ) {
        if (isDown) pressed += evdev else pressed -= evdev
        send(FfiInputEvent.Key(evdev.toUInt(), isDown))
    }

    /** For when this phone will not hear that the keys go up. */
    fun letGo() = pressed.toList().forEach { move(it, isDown = false) }
}
