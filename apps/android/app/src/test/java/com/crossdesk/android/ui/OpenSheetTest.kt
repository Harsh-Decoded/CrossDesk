package com.crossdesk.android.ui

import com.crossdesk.android.FakeCore
import com.crossdesk.android.note
import com.crossdesk.android.overview
import com.crossdesk.android.person
import com.crossdesk.android.viewer.FakeSession
import com.crossdesk.android.viewer.Headphones
import com.crossdesk.android.viewer.InputMode
import com.crossdesk.android.viewer.InputModeChoice
import com.crossdesk.android.viewer.LiveSession
import com.crossdesk.android.viewer.PictureFeed
import com.crossdesk.android.viewer.SessionView
import com.crossdesk.android.viewer.Target
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.NoteKind

class OpenSheetTest {
    private val someone = overview(persons = listOf(person("s1", "AAAA")))
    private val session = LiveSession(FakeCore(), FakeSession(), PictureFeed(), InputModeChoice(InputMode.MOUSE) {}, Headphones())
    private val live = SessionView.Live(session)
    private val ended = SessionView.Message(Target("AAAA", "Front desk", "windows"), note(NoteKind.ENDED_THERE, "Session ended"))

    @Test
    fun theSheetsOfASessionCloseWithIt() {
        assertTrue(OpenSheet.More.fits(someone, live))
        assertTrue(OpenSheet.People.fits(someone, live))
        assertFalse(OpenSheet.More.fits(someone, ended))
        assertFalse(OpenSheet.People.fits(someone, null))
    }

    @Test
    fun theSheetOfThePeopleClosesAfterTheLastOne() {
        assertFalse(OpenSheet.People.fits(overview(), live))
    }

    @Test
    fun otherSheetsStayUntilTheyAreClosed() {
        assertTrue(OpenSheet.Password.fits(overview(), null))
        assertTrue(OpenSheet.Forget("AAAA", "Front desk").fits(overview(), ended))
    }
}
