package com.crossdesk.android.viewer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiInputEvent

class TypingTest {
    private val sent = mutableListOf<FfiInputEvent>()
    private val keys = SpecialKeys { sent += it }
    private val typing = Typing(keys) { sent += it }

    private fun pressed(evdev: Int) = listOf(FfiInputEvent.Key(evdev.toUInt(), true), FfiInputEvent.Key(evdev.toUInt(), false))

    @Test
    fun anEmojiStaysWhole() {
        typing.type("a😀é")

        assertEquals(listOf("a", "😀", "é").map { FfiInputEvent.Text(it) }, sent)
    }

    @Test
    fun aNewLineIsTheEnterKey() {
        typing.type("\n")

        assertEquals(pressed(KeyMap.ENTER), sent)
    }

    @Test
    fun aLetterWithCtrlIsAKey() {
        keys.toggle(ModifierKey.CTRL)
        typing.type("c")

        val ctrl = ModifierKey.CTRL.evdev.toUInt()
        assertEquals(listOf(FfiInputEvent.Key(ctrl, true)) + pressed(46) + FfiInputEvent.Key(ctrl, false), sent)
    }

    @Test
    fun aKeyThatIsStillDownGoesUpWhenTypingEnds() {
        typing.move(ModifierKey.ALT.evdev, isDown = true)
        typing.letGo()
        assertEquals(pressed(ModifierKey.ALT.evdev), sent)

        sent.clear()
        typing.letGo()
        assertTrue(sent.isEmpty())
    }
}
