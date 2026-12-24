package com.crossdesk.android.viewer

import com.crossdesk.android.FakeCore
import com.crossdesk.android.fileRow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FileAction

class SessionFilesTest {
    private val core = FakeCore()
    private val session = FakeSession()
    private val files = SessionFiles(core, session)

    private val shown get() = files.lines.value

    @Test
    fun aKnownLineChangesInItsPlace() {
        files.show(fileRow("plan"))
        files.show(fileRow("photo"))

        files.show(fileRow("plan", note = "31 of 48 MB"))

        assertEquals(listOf(fileRow("plan", note = "31 of 48 MB"), fileRow("photo")), shown)
    }

    @Test
    fun aLineThatIsOverGoes() {
        files.show(fileRow("plan"))
        files.show(fileRow("photo"))

        files.show(fileRow("plan").copy(over = true))
        assertEquals(listOf(fileRow("photo")), shown)

        files.show(fileRow("never seen").copy(over = true))
        assertEquals(listOf(fileRow("photo")), shown)
    }

    @Test
    fun filesOfPeopleAtThisPhoneHaveNoLine() {
        files.show(fileRow("plan", sessionId = "a visitor"))

        assertTrue(shown.isEmpty())
    }

    @Test
    fun aClosedLineGoesAtOnce() {
        val row = fileRow("plan", FileAction.SHOW)
        files.show(row)

        files.close(row)

        assertTrue(shown.isEmpty())
        assertEquals(listOf("close file plan"), core.calls)
    }

    @Test
    fun theCoreSaysWhetherFilesCanBeChosen() {
        assertTrue(files.canChoose())

        session.canOffer = false
        assertFalse(files.canChoose())
    }
}
