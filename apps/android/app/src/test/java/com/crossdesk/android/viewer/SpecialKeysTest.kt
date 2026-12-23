package com.crossdesk.android.viewer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiInputEvent

class SpecialKeysTest {
    private val sent = mutableListOf<FfiInputEvent>()

    @Test
    fun stickyModifiersWrapTheNextKeyOnly() {
        val keys = SpecialKeys { sent += it }
        keys.toggle(ModifierKey.CTRL)
        keys.press(46)
        keys.press(46)
        val ctrl = ModifierKey.CTRL.evdev.toUInt()
        assertEquals(
            listOf(
                FfiInputEvent.Key(ctrl, true),
                FfiInputEvent.Key(46u, true),
                FfiInputEvent.Key(46u, false),
                FfiInputEvent.Key(ctrl, false),
                FfiInputEvent.Key(46u, true),
                FfiInputEvent.Key(46u, false),
            ),
            sent,
        )
        assertTrue(keys.held.value.isEmpty())
    }

    @Test
    fun aHeldKeyLetsGoWhenItIsTouchedAgain() {
        val keys = SpecialKeys { sent += it }
        keys.toggle(ModifierKey.ALT)
        keys.toggle(ModifierKey.WIN)
        keys.toggle(ModifierKey.ALT)
        assertEquals(setOf(ModifierKey.WIN), keys.held.value)

        keys.letGo()
        assertTrue(keys.held.value.isEmpty())
        assertTrue(sent.isEmpty())
    }
}
