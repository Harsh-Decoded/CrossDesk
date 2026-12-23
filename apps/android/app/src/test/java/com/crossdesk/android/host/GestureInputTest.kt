package com.crossdesk.android.host

import org.junit.Assert.assertEquals
import org.junit.Test

class GestureInputTest {
    @Test
    fun backspaceRemovesOneCharacterOrOneEmoji() {
        assertEquals("caf", withoutLastCharacter("café"))
        assertEquals("a", withoutLastCharacter("a😀"))
        assertEquals("", withoutLastCharacter(""))
    }
}
