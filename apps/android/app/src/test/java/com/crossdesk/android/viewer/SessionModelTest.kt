package com.crossdesk.android.viewer

import com.crossdesk.android.EVERYTHING
import com.crossdesk.android.FakeCore
import com.crossdesk.android.LateWorker
import com.crossdesk.android.ONLY_WATCH
import com.crossdesk.android.fileRow
import com.crossdesk.android.files.ChosenBytes
import com.crossdesk.android.note
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.ChosenFile
import uniffi.crossdesk_ffi.Connection
import uniffi.crossdesk_ffi.FileAction
import uniffi.crossdesk_ffi.FileRow
import uniffi.crossdesk_ffi.NoteKind
import uniffi.crossdesk_ffi.SessionNews
import uniffi.crossdesk_ffi.SessionScreen

class SessionModelTest {
    private val core = FakeCore()
    private val session = FakeSession()
    private val headphones = Headphones()
    private val fileNews = MutableSharedFlow<FileRow>(extraBufferCapacity = 1)
    private val model = newModel(Dispatchers.Unconfined)
    private val desk = Target("AAAA", "Front desk", "windows")

    private val shownNote get() = (model.view.value as SessionView.Message).note
    private val shownTools get() =
        (model.view.value as SessionView.Live)
            .session.tools.value
    private val shownRights get() = shownTools.rights
    private val shownLines get() =
        (model.view.value as SessionView.Live)
            .session.files.lines.value

    private fun newModel(worker: CoroutineDispatcher): SessionModel {
        val inputModes = InputModeChoice(InputMode.MOUSE) {}
        return SessionModel(core, inputModes, headphones, fileNews, { 4096u }, CoroutineScope(Dispatchers.Unconfined), worker)
    }

    /** Starts a session, and gives back the way for news about it. */
    private fun startSession(): SessionScreen {
        lateinit var screen: SessionScreen
        core.answer = {
            screen = it
            Connection.Started(session)
        }
        model.connect(desk)
        return screen
    }

    @Test
    fun aNewSessionMayComeOutOfTheLoudspeaker() {
        headphones.areGone(areThere = true)

        startSession()

        assertFalse(headphones.areGone(areThere = false))
    }

    @Test
    fun showsWhatTheCoreSaysUntilTheSessionStarts() {
        val shown = mutableListOf<String>()
        core.answer = { screen ->
            shown += shownNote.title
            screen.onNews(SessionNews.Waiting(note(NoteKind.WAITING, "Waiting for someone")))
            shown += shownNote.title
            Connection.Started(session)
        }

        model.connect(desk)

        assertEquals(listOf("Connecting to AAAA", "Waiting for someone"), shown)
        assertTrue(model.view.value is SessionView.Live)
    }

    @Test
    fun aRefusalStaysOnTheScreenWithItsDevice() {
        val refusal = note(NoteKind.DECLINED, "Front desk declined")
        core.answer = { Connection.Refused(refusal) }

        model.connect(desk, "correct horse")

        assertEquals(SessionView.Message(desk, refusal), model.view.value)
        assertEquals(listOf("connect AAAA correct horse"), core.calls)
    }

    @Test
    fun aCoreThatCannotEvenTryIsAMessageToo() {
        core.problem = "No space left."

        model.connect(desk)

        assertEquals("No space left.", shownNote.text)
    }

    @Test
    fun newRightsCountAlsoWhenTheyAreFasterThanTheSession() {
        core.answer = { screen ->
            screen.onNews(SessionNews.Rights(ONLY_WATCH))
            Connection.Started(session)
        }

        model.connect(desk)
        assertEquals(ONLY_WATCH, shownRights)
    }

    @Test
    fun newRightsChangeTheRunningSession() {
        val screen = startSession()
        assertEquals(EVERYTHING, shownRights)

        screen.onNews(SessionNews.Rights(ONLY_WATCH))
        assertEquals(ONLY_WATCH, shownRights)
    }

    @Test
    fun whyThereIsNoSoundCountsAlsoWhenItIsFasterThanTheSession() {
        lateinit var screen: SessionScreen
        core.answer = {
            screen = it
            it.onNews(SessionNews.NoSound("Front desk PC has no sound output"))
            Connection.Started(session)
        }

        model.connect(desk)
        assertEquals("Front desk PC has no sound output", shownTools.noSound)

        screen.onNews(SessionNews.NoSound(null))
        assertNull(shownTools.noSound)
    }

    @Test
    fun theSoundStaysOffAfterTheHeadphonesArePulledOut() {
        startSession()

        model.silence()

        assertFalse(shownTools.hearsSound)
        assertEquals(listOf("sound false"), session.calls)
    }

    @Test
    fun withoutASessionThereIsNothingToSilence() {
        model.silence()

        assertNull(model.view.value)
    }

    @Test
    fun aSessionThatEndsBeforeItShowsDoesNotShow() {
        core.answer = { screen ->
            screen.onNews(SessionNews.Ended(note(NoteKind.ENDED_THERE, "Front desk ended the session")))
            Connection.Started(session)
        }

        model.connect(desk)

        assertEquals("Front desk ended the session", shownNote.title)
    }

    @Test
    fun theMessageAfterASessionIsAboutTheDeviceThatAnswered() {
        val screen = startSession()

        screen.onNews(SessionNews.Ended(note(NoteKind.ENDED_THERE, "Session ended")))

        assertEquals(Target("FFFF", "Front desk PC", "windows"), (model.view.value as SessionView.Message).target)
    }

    @Test
    fun disconnectEndsTheSessionAndWaitsForItsMessage() {
        startSession()

        model.disconnect()

        assertEquals(listOf("end"), session.calls)
        assertTrue(model.view.value is SessionView.Live)
    }

    @Test
    fun whatAnOldAttemptSaysDoesNotCount() {
        val old = startSession()
        model.close()
        assertNull(model.view.value)
        assertEquals("disconnect", core.calls.last())

        old.onNews(SessionNews.Ended(note(NoteKind.ENDED_HERE, "Session ended")))
        assertNull(model.view.value)
    }

    @Test
    fun anAttemptThatIsLeftBeforeItsTurnIsNotMade() {
        val worker = LateWorker()
        val model = newModel(worker)

        model.connect(desk)
        model.close()
        worker.doIt()

        assertEquals(listOf("disconnect"), core.calls)
    }

    @Test
    fun aSessionWithoutAPageIsEnded() {
        core.answer = {
            model.close()
            Connection.Started(session)
        }

        model.connect(desk)

        assertNull(model.view.value)
        assertEquals(listOf("end"), session.calls)
    }

    @Test
    fun aNewSessionHasTheLinesThatAreThereAlready() {
        core.files = listOf(fileRow("plan"))

        startSession()

        assertEquals(listOf(fileRow("plan")), shownLines)
    }

    @Test
    fun newsAboutFilesGoesToTheSessionOnTheScreen() {
        fileNews.tryEmit(fileRow("before"))
        startSession()

        fileNews.tryEmit(fileRow("plan"))
        assertEquals(listOf(fileRow("plan")), shownLines)

        model.close()
        fileNews.tryEmit(fileRow("after"))
        assertNull(model.view.value)
    }

    @Test
    fun offersWhatThePersonChoseWithoutWaitingForIt() {
        val worker = LateWorker()
        val model = newModel(worker)
        core.answer = { Connection.Started(session) }
        model.connect(desk)
        worker.doIt()
        val file = ChosenFile("plan.pdf", 3u, null, ChosenBytes { null })

        model.offerFiles { listOf(file) }
        assertTrue(session.offered.isEmpty())

        worker.doIt()
        assertEquals(listOf(file), session.offered)
    }

    @Test
    fun theNewestChoiceCountsAlsoIfAnOlderOneTakesLonger() {
        val worker = LateWorker()
        val model = newModel(worker)
        core.answer = { Connection.Started(session) }
        model.connect(desk)
        worker.doIt()
        val local = ChosenFile("plan.pdf", 3u, null, ChosenBytes { null })
        val inACloud = ChosenFile("roof.pdf", 3u, null, ChosenBytes { null })

        model.offerFiles {
            // The person sees nothing happen, and chooses something else.
            model.offerFiles { listOf(local) }
            listOf(inACloud)
        }
        worker.doIt()

        assertEquals(listOf(local), session.offered)
    }

    @Test
    fun whatIsChosenAfterTheSessionIsNotEvenLookedAt() {
        model.offerFiles { error("Nobody needs the files.") }

        assertTrue(session.offered.isEmpty())
    }

    @Test
    fun everyButtonOfALineDoesWhatItSays() {
        startSession()
        val shown = mutableListOf<String>()
        val press = { action: FileAction, paths: List<String> ->
            model.press(fileRow("plan", action, paths = paths)) { shown += it }
        }

        press(FileAction.CANCEL, emptyList())
        press(FileAction.PASTE, emptyList())
        press(FileAction.SAVE, emptyList())
        press(FileAction.SHOW, listOf("Download/CrossDesk/plan.pdf", "Download/CrossDesk/Plans"))
        press(FileAction.CLOSE, emptyList())

        assertEquals(listOf("stop plan", "paste", "save 4096"), session.calls)
        assertEquals(listOf("Download/CrossDesk"), shown)
        assertEquals("close file plan", core.calls.last())
    }

    @Test
    fun aFileWithoutAPlaceCannotBeShown() {
        startSession()

        model.press(fileRow("plan", FileAction.SHOW)) { error("There is no folder.") }
    }
}
