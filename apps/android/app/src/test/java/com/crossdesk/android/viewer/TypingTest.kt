package com.crossdesk.android.viewer

import android.view.KeyEvent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiInputEvent

class TypingTest {
    private val sent = mutableListOf<FfiInputEvent>()
    private val keys = SpecialKeys { sent += it }
    private val typing = Typing(keys) { sent += it }

    private fun key(
        evdev: Int,
        isDown: Boolean,
    ) = FfiInputEvent.Key(evdev.toUInt(), isDown)

    private fun pressed(evdev: Int) = listOf(key(evdev, true), key(evdev, false))

    /** A key of a real keyboard. The answer is whether it goes as a key, and not as text. */
    private fun move(
        code: Int,
        isDown: Boolean,
        types: Char = '\u0000',
        withCtrl: Boolean = false,
        withAlt: Boolean = false,
    ) = typing.handle(HardwareKey(code, isDown, types.code, withCtrl, withAlt, isMetaHeld = false))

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
    fun keysThatTypeNothingGoAsKeys() {
        assertTrue(move(KeyEvent.KEYCODE_DPAD_LEFT, isDown = true))
        assertTrue(move(KeyEvent.KEYCODE_DPAD_LEFT, isDown = false))
        assertTrue(move(KeyEvent.KEYCODE_ENTER, isDown = true, types = '\n'))
        assertTrue(move(KeyEvent.KEYCODE_ENTER, isDown = false, types = '\n'))

        assertEquals(pressed(105) + pressed(KeyMap.ENTER), sent)
    }

    @Test
    fun plainTextIsLeftToTheField() {
        for ((code, character) in listOf(KeyEvent.KEYCODE_A to 'a', KeyEvent.KEYCODE_MINUS to '-', KeyEvent.KEYCODE_SPACE to ' ')) {
            assertFalse(move(code, isDown = true, types = character))
            assertFalse(move(code, isDown = false, types = character))
        }
        assertTrue(sent.isEmpty())
    }

    @Test
    fun aShortcutOfARealKeyboardGoesUpAsItWentDown() {
        assertTrue(move(KeyEvent.KEYCODE_CTRL_LEFT, isDown = true, withCtrl = true))
        assertTrue(move(KeyEvent.KEYCODE_C, isDown = true, withCtrl = true))
        assertTrue(move(KeyEvent.KEYCODE_CTRL_LEFT, isDown = false))
        assertTrue(move(KeyEvent.KEYCODE_C, isDown = false, types = 'c'))

        assertEquals(listOf(key(29, true), key(46, true), key(29, false), key(46, false)), sent)
    }

    @Test
    fun theLeftAltKeyMakesAShortcutAndTheRightOneTypes() {
        move(KeyEvent.KEYCODE_ALT_LEFT, isDown = true, withAlt = true)
        assertTrue(move(KeyEvent.KEYCODE_Q, isDown = true, types = 'q', withAlt = true))
        typing.letGo()
        sent.clear()

        assertTrue(move(KeyEvent.KEYCODE_ALT_RIGHT, isDown = true, withAlt = true))
        for ((code, character) in listOf(KeyEvent.KEYCODE_Q to '@', KeyEvent.KEYCODE_E to '€')) {
            assertFalse(move(code, isDown = true, types = character, withAlt = true))
            assertFalse(move(code, isDown = false, types = character, withAlt = true))
        }
        assertTrue(move(KeyEvent.KEYCODE_ALT_RIGHT, isDown = false))
        assertTrue("Alt and @ would be a shortcut there", sent.isEmpty())
    }

    @Test
    fun theRightAltKeyGoesWithAKeyThatTypesNothing() {
        move(KeyEvent.KEYCODE_ALT_RIGHT, isDown = true, withAlt = true)
        move(KeyEvent.KEYCODE_DPAD_LEFT, isDown = true, withAlt = true)
        move(KeyEvent.KEYCODE_DPAD_LEFT, isDown = false, withAlt = true)
        move(KeyEvent.KEYCODE_ALT_RIGHT, isDown = false)

        assertEquals(listOf(key(100, true)) + pressed(105) + key(100, false), sent)
    }

    @Test
    fun ctrlOfTheExtraKeysCountsForOneKeyOfARealKeyboard() {
        keys.toggle(ModifierKey.CTRL)
        move(KeyEvent.KEYCODE_DPAD_LEFT, isDown = true)
        move(KeyEvent.KEYCODE_DPAD_LEFT, isDown = false)

        assertEquals(listOf(key(29, true)) + pressed(105) + key(29, false), sent)
        assertFalse(keys.hasHeldModifiers)
    }

    @Test
    fun aKeyThatIsStillDownGoesUpWhenTypingEnds() {
        move(KeyEvent.KEYCODE_ALT_LEFT, isDown = true, withAlt = true)
        typing.letGo()
        assertEquals(pressed(ModifierKey.ALT.evdev), sent)

        sent.clear()
        typing.letGo()
        assertTrue(sent.isEmpty())
    }
}
