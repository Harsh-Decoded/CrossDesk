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

    /** A key of a real keyboard goes down or up. */
    fun move(
        evdev: Int,
        isDown: Boolean,
    ) {
        if (isDown) pressed += evdev else pressed -= evdev
        send(FfiInputEvent.Key(evdev.toUInt(), isDown))
    }

    /** For when this phone will not hear that the keys go up. */
    fun letGo() = pressed.toList().forEach { move(it, isDown = false) }
}
