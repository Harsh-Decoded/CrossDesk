package com.crossdesk.android.viewer

import com.crossdesk.android.EVERYTHING
import com.crossdesk.android.FakeCore
import com.crossdesk.android.ONLY_WATCH
import com.crossdesk.android.fileRow
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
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

    /** What a screen reader says. */
    private val said = mutableListOf<String>()

    init {
        CoroutineScope(Dispatchers.Unconfined).launch { files.news.collect { said += it } }
    }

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
    fun theLinesFromBeforeAreAskedFor() {
        core.files = listOf(fileRow("plan"), fileRow("other", sessionId = "a visitor"))

        files.showEarlier()

        assertEquals(listOf(fileRow("plan")), shown)
    }

    @Test
    fun aScreenReaderSaysAStartAndAnEndButNotEveryPercent() {
        files.show(fileRow("plan", FileAction.PASTE, note = "Tap Paste."))
        files.show(fileRow("plan", note = "Sending, 1 of 48 MB"))
        files.show(fileRow("plan", note = "Sending, 31 of 48 MB"))
        files.show(fileRow("plan", FileAction.SHOW, note = "48 MB, saved in Downloads"))

        assertEquals(listOf("plan.pdf. Tap Paste.", "plan.pdf. Sending, 1 of 48 MB", "plan.pdf. 48 MB, saved in Downloads"), said)
    }

    @Test
    fun aScreenReaderSaysTheEndOfFilesThatArrivedAtTheComputer() {
        val row = fileRow("plan", note = "Sending, 31 of 48 MB")
        files.show(row)
        said.clear()

        // How far they were is not true any more.
        files.show(row.copy(over = true))
        assertEquals(listOf("plan.pdf"), said)

        files.show(row)
        said.clear()
        files.show(row.copy(note = "Sent, 48 MB", over = true))
        assertEquals(listOf("plan.pdf. Sent, 48 MB"), said)
    }

    @Test
    fun aLineThatThePersonNeedsNoMoreIsNoNews() {
        val row = fileRow("plan", FileAction.SAVE, note = "On Front desk PC, 48 MB")
        files.show(row)
        said.clear()

        files.show(row)
        files.show(row.copy(over = true))
        files.show(fileRow("never seen").copy(over = true))

        assertEquals(emptyList<String>(), said)
    }

    @Test
    fun aScreenReaderSaysTheSameProblemAgainIfThePersonTriesAgain() {
        val problem = fileRow("problem", FileAction.CLOSE, note = "Front desk PC does not allow files.").copy(problem = true)

        files.show(problem)
        files.show(problem)

        assertEquals(List(2) { "plan.pdf. Front desk PC does not allow files." }, said)
    }

    @Test
    fun filesCanOnlyBePastedOnAComputerThatMayBeControlled() {
        val onAPhone = SessionFiles(core, FakeSession(isPhone = true))

        assertTrue(files.canBePasted(EVERYTHING))
        assertFalse(files.canBePasted(ONLY_WATCH))
        assertFalse(onAPhone.canBePasted(EVERYTHING))
    }

    @Test
    fun theCoreSaysWhetherFilesCanBeChosen() {
        assertTrue(files.canChoose())

        session.canOffer = false
        assertFalse(files.canChoose())
    }
}
