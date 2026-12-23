package com.crossdesk.android.viewer

import uniffi.crossdesk_ffi.FfiInputEvent

/** What is typed on this phone, on its own keyboard or on a real one. */
class Typing(
    private val keys: SpecialKeys,
    private val send: (FfiInputEvent) -> Unit,
) {
    /** Keys of a real keyboard that are down now. */
    private val pressed = mutableSetOf<Int>()

    /**
     * On many keyboards the right Alt key only helps to type, like @. So the other device hears of it together
     * with the first key that is not text: "Alt @" would be a shortcut there.
     */
    private var isRightAltHeld = false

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
        if (evdev == KeyMap.ALT_RIGHT) {
            isRightAltHeld = true
            return true
        }
        if (key.isText(isRightAltHeld && ModifierKey.ALT.evdev !in pressed)) return false
        if (isRightAltHeld && KeyMap.ALT_RIGHT !in pressed && !KeyMap.isModifier(evdev)) {
            move(KeyMap.ALT_RIGHT, isDown = true)
        }
        if (keys.hasHeldModifiers && !KeyMap.isModifier(evdev)) keys.press(evdev) else move(evdev, isDown = true)
        return true
    }

    /** What went down as a key also goes up as one, whatever is held by then. */
    private fun release(evdev: Int): Boolean {
        if (evdev == KeyMap.ALT_RIGHT) isRightAltHeld = false
        if (evdev !in pressed) return evdev == KeyMap.ALT_RIGHT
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
    fun letGo() {
        isRightAltHeld = false
        pressed.toList().forEach { move(it, isDown = false) }
    }
}
