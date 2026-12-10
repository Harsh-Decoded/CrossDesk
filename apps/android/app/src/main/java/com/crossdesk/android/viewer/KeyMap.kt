package com.crossdesk.android.viewer

import android.view.KeyEvent

/** A key the phone keyboard does not have, sent from the extra keys bar. */
data class RemoteKey(
    val label: String,
    val evdev: Int,
)

/** A shortcut the remote computer understands, e.g. Ctrl+Alt+Del. */
data class Shortcut(
    val label: String,
    val evdevs: List<Int>,
)

/** Keys that stay held for the next key press, like Ctrl on the extra keys bar. */
enum class ModifierKey(
    val label: String,
    val evdev: Int,
) {
    CTRL("Ctrl", 29),
    ALT("Alt", 56),
    SHIFT("Shift", 42),
    WIN("Win", 125),
}

/** Hardware keyboard keys to Linux evdev codes, the key format CDRP uses. */
object KeyMap {
    const val BACKSPACE = 14
    const val ENTER = 28

    val extraKeys =
        listOf(
            RemoteKey("Esc", 1),
            RemoteKey("Tab", 15),
            RemoteKey("↑", 103),
            RemoteKey("↓", 108),
            RemoteKey("←", 105),
            RemoteKey("→", 106),
            RemoteKey("Home", 102),
            RemoteKey("End", 107),
            RemoteKey("PgUp", 104),
            RemoteKey("PgDn", 109),
            RemoteKey("Ins", 110),
            RemoteKey("Del", 111),
            RemoteKey("PrtSc", 99),
        ) + (1..12).map { number -> RemoteKey("F$number", functionKey(number)) }

    val shortcuts =
        listOf(
            Shortcut("Ctrl+Alt+Del", listOf(29, 56, 111)),
            Shortcut("Task Manager (Ctrl+Shift+Esc)", listOf(29, 42, 1)),
            Shortcut("Switch windows (Alt+Tab)", listOf(56, 15)),
            Shortcut("Close window (Alt+F4)", listOf(56, 62)),
            Shortcut("Start menu (Win)", listOf(125)),
            Shortcut("Show desktop (Win+D)", listOf(125, 32)),
            Shortcut("Lock (Win+L)", listOf(125, 38)),
            Shortcut("Copy (Ctrl+C)", listOf(29, 46)),
            Shortcut("Paste (Ctrl+V)", listOf(29, 47)),
        )

    /** Buttons of a remote phone. The Android host turns these codes into system actions. */
    val phoneBack = Shortcut("Back", listOf(158))
    val phoneHome = Shortcut("Home", listOf(172))
    val phoneRecentApps = Shortcut("Recent apps", listOf(580))
    val phoneActions =
        listOf(
            Shortcut("Notifications", listOf(444)),
            Shortcut("Lock screen", listOf(152)),
            Shortcut("Take a screenshot", listOf(99)),
            Shortcut("Power menu", listOf(116)),
        )

    /** Phones and tablets get phone buttons instead of computer shortcuts. */
    fun isPhone(platform: String): Boolean = platform == "android" || platform == "ios"

    private fun functionKey(number: Int): Int =
        when (number) {
            11 -> 87
            12 -> 88
            else -> 58 + number
        }

    /** Letters and digits typed while Ctrl or Alt is held must be sent as keys, not text. */
    fun charToEvdev(char: Char): Int? =
        when (char) {
            in 'a'..'z' -> letterCodes[LETTERS.indexOf(char.uppercaseChar())]
            in 'A'..'Z' -> letterCodes[LETTERS.indexOf(char)]
            '0' -> 11
            in '1'..'9' -> char - '1' + 2
            ' ' -> 57
            else -> null
        }

    private const val LETTERS = "QWERTYUIOPASDFGHJKLZXCVBNM"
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
            KeyEvent.KEYCODE_SYSRQ to 99,
        )

    /** Letters, digits and space arrive through the text field; other keys go as key presses. */
    fun isText(keyCode: Int): Boolean =
        keyCode in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z ||
            keyCode in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9 ||
            keyCode == KeyEvent.KEYCODE_SPACE

    fun toEvdev(keyCode: Int): Int? =
        when (keyCode) {
            in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z -> letterCodes[LETTERS.indexOf('A' + (keyCode - KeyEvent.KEYCODE_A))]
            KeyEvent.KEYCODE_0 -> 11
            in KeyEvent.KEYCODE_1..KeyEvent.KEYCODE_9 -> keyCode - KeyEvent.KEYCODE_1 + 2
            in KeyEvent.KEYCODE_F1..KeyEvent.KEYCODE_F10 -> keyCode - KeyEvent.KEYCODE_F1 + 59
            KeyEvent.KEYCODE_F11 -> 87
            KeyEvent.KEYCODE_F12 -> 88
            else -> special[keyCode]
        }
}
