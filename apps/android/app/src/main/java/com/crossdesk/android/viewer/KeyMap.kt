package com.crossdesk.android.viewer

import android.view.KeyEvent

/** Hardware keyboard keys to Linux evdev codes, the key format CDRP uses. */
object KeyMap {
    private val letters = "QWERTYUIOPASDFGHJKLZXCVBNM"
    private val letterCodes = listOf(16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 30, 31, 32, 33, 34, 35, 36, 37, 38, 44, 45, 46, 47, 48, 49, 50)

    private val special =
        mapOf(
            KeyEvent.KEYCODE_ESCAPE to 1,
            KeyEvent.KEYCODE_MINUS to 12,
            KeyEvent.KEYCODE_EQUALS to 13,
            KeyEvent.KEYCODE_DEL to 14,
            KeyEvent.KEYCODE_TAB to 15,
            KeyEvent.KEYCODE_LEFT_BRACKET to 26,
            KeyEvent.KEYCODE_RIGHT_BRACKET to 27,
            KeyEvent.KEYCODE_ENTER to 28,
            KeyEvent.KEYCODE_CTRL_LEFT to 29,
            KeyEvent.KEYCODE_SEMICOLON to 39,
            KeyEvent.KEYCODE_APOSTROPHE to 40,
            KeyEvent.KEYCODE_GRAVE to 41,
            KeyEvent.KEYCODE_SHIFT_LEFT to 42,
            KeyEvent.KEYCODE_BACKSLASH to 43,
            KeyEvent.KEYCODE_COMMA to 51,
            KeyEvent.KEYCODE_PERIOD to 52,
            KeyEvent.KEYCODE_SLASH to 53,
            KeyEvent.KEYCODE_SHIFT_RIGHT to 54,
            KeyEvent.KEYCODE_ALT_LEFT to 56,
            KeyEvent.KEYCODE_SPACE to 57,
            KeyEvent.KEYCODE_CAPS_LOCK to 58,
            KeyEvent.KEYCODE_CTRL_RIGHT to 97,
            KeyEvent.KEYCODE_ALT_RIGHT to 100,
            KeyEvent.KEYCODE_MOVE_HOME to 102,
            KeyEvent.KEYCODE_DPAD_UP to 103,
            KeyEvent.KEYCODE_PAGE_UP to 104,
            KeyEvent.KEYCODE_DPAD_LEFT to 105,
            KeyEvent.KEYCODE_DPAD_RIGHT to 106,
            KeyEvent.KEYCODE_MOVE_END to 107,
            KeyEvent.KEYCODE_DPAD_DOWN to 108,
            KeyEvent.KEYCODE_PAGE_DOWN to 109,
            KeyEvent.KEYCODE_INSERT to 110,
            KeyEvent.KEYCODE_FORWARD_DEL to 111,
            KeyEvent.KEYCODE_META_LEFT to 125,
            KeyEvent.KEYCODE_META_RIGHT to 126,
        )

    fun toEvdev(keyCode: Int): Int? {
        if (keyCode in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z) {
            val letter = 'A' + (keyCode - KeyEvent.KEYCODE_A)
            return letterCodes[letters.indexOf(letter)]
        }
        if (keyCode in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9) {
            val digit = keyCode - KeyEvent.KEYCODE_0
            return if (digit == 0) 11 else digit + 1
        }
        if (keyCode in KeyEvent.KEYCODE_F1..KeyEvent.KEYCODE_F12) {
            val number = keyCode - KeyEvent.KEYCODE_F1 + 1
            return if (number <= 10) 58 + number else 76 + number
        }
        return special[keyCode]
    }
}
