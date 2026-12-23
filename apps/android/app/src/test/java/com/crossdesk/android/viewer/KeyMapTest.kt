package com.crossdesk.android.viewer

import android.view.KeyEvent
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class KeyMapTest {
    @Test
    fun mapsKeysToEvdev() {
        assertEquals(30, KeyMap.toEvdev(KeyEvent.KEYCODE_A))
        assertEquals(11, KeyMap.toEvdev(KeyEvent.KEYCODE_0))
        assertEquals(59, KeyMap.toEvdev(KeyEvent.KEYCODE_F1))
        assertEquals(88, KeyMap.toEvdev(KeyEvent.KEYCODE_F12))
        assertEquals(28, KeyMap.toEvdev(KeyEvent.KEYCODE_ENTER))
        assertNull(KeyMap.toEvdev(KeyEvent.KEYCODE_VOLUME_UP))
    }

    @Test
    fun mapsWhatIsTypedWhileCtrlIsHeld() {
        assertEquals(46, KeyMap.charToEvdev('c'))
        assertEquals(46, KeyMap.charToEvdev('C'))
        assertEquals(11, KeyMap.charToEvdev('0'))
        assertEquals(2, KeyMap.charToEvdev('1'))
        assertNull(KeyMap.charToEvdev('é'))
    }
}
