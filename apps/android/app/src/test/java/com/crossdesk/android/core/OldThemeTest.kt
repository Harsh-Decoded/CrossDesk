package com.crossdesk.android.core

import com.crossdesk.android.FakeCore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.Theme

/** The first start after an update from 1.3.2. */
class OldThemeTest {
    private val core = FakeCore()

    /** What the earlier version left on the phone. */
    private var old: String? = null

    private fun start() = takeOverOldTheme(old, core) { old = null }

    @Test
    fun theThemeIsMovedIntoTheSettingsOnce() {
        old = "DARK"
        start()
        start()

        assertEquals(listOf("theme DARK"), core.calls)
        assertNull(old)
    }

    @Test
    fun nothingChangesOnANewPhone() {
        start()

        assertTrue(core.calls.isEmpty())
    }

    @Test
    fun aThemeThatWasChosenSinceThenStays() {
        core.useTheme(Theme.LIGHT)
        old = "DARK"
        start()

        assertEquals(listOf("theme LIGHT"), core.calls)
        assertNull(old)
    }

    @Test
    fun whatIsNoThemeIsForgotten() {
        old = "PURPLE"
        start()

        assertTrue(core.calls.isEmpty())
        assertNull(old)
    }

    @Test
    fun itStaysForTheNextStartIfItCouldNotBeSaved() {
        old = "DARK"
        core.problem = "The settings could not be saved."
        start()
        assertEquals("DARK", old)

        core.problem = null
        start()
        assertEquals(listOf("theme DARK"), core.calls)
        assertNull(old)
    }
}
