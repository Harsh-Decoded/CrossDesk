package com.crossdesk.android.host

import com.crossdesk.android.EVERYTHING
import com.crossdesk.android.FakeCore
import com.crossdesk.android.core.ChangeMark
import com.crossdesk.android.core.OverviewStore
import com.crossdesk.android.overview
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.Access
import uniffi.crossdesk_ffi.Appearance
import uniffi.crossdesk_ffi.Ask
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FrameSource
import uniffi.crossdesk_ffi.FrameSourceFactory
import uniffi.crossdesk_ffi.HostScreen
import uniffi.crossdesk_ffi.InputSink
import uniffi.crossdesk_ffi.NoHandle
import uniffi.crossdesk_ffi.Notice
import uniffi.crossdesk_ffi.Person
import uniffi.crossdesk_ffi.SoundSource

class AccessModelTest {
    private val scope = CoroutineScope(Dispatchers.Unconfined)
    private var questions = 0
    private var stops = 0

    @After
    fun end() = scope.cancel()

    private fun model(core: FakeCore): AccessModel {
        val overviews = OverviewStore(core, ChangeMark(), Dispatchers.Unconfined) { emptyList() }
        val model = AccessModel(core, StrictPasswords, overviews, scope, Dispatchers.Unconfined) { stops++ }
        scope.launch { model.questions.collect { questions++ } }
        return model
    }

    @Test
    fun androidIsAskedBeforeTheCoreLetsAnybodyIn() {
        val core = FakeCore()
        val model = model(core)

        model.choose(Access.ASK)
        assertEquals(1, questions)
        assertEquals(Access.ASK, model.progress.value.picked)
        assertTrue(core.calls.isEmpty())

        model.start(PORTS)
        assertEquals(listOf("share", "access ASK"), core.calls)
        assertEquals(AccessProgress(), model.progress.value)
    }

    @Test
    fun aRefusalLeavesItAtNobody() {
        val core = FakeCore()
        val model = model(core)

        model.choose(Access.ASK)
        model.refused()

        assertEquals(AccessProgress(isRefused = true), model.progress.value)
        assertTrue(core.calls.isEmpty())
    }

    @Test
    fun anotherChoiceDoesNotAskAndroidAgain() {
        val core = FakeCore(overview(Access.ASK, isPasswordSet = true)).apply { isShared = true }

        model(core).choose(Access.ONLY_PASSWORD)

        assertEquals(0, questions)
        assertEquals(listOf("access ONLY_PASSWORD"), core.calls)
    }

    @Test
    fun aChoiceWithPasswordNeedsOneFirst() {
        val core = FakeCore(overview(Access.ASK)).apply { isShared = true }
        val model = model(core)

        model.choose(Access.ONLY_PASSWORD)
        assertEquals(Access.ONLY_PASSWORD, model.progress.value.passwordFor)
        assertEquals("The passwords differ.", model.savePassword("correct horse", "correct", canHear = true))
        assertTrue(core.calls.isEmpty())

        assertNull(model.savePassword("correct horse", "correct horse", canHear = true))
        assertEquals(listOf("access ONLY_PASSWORD correct horse"), core.calls)
        assertEquals(AccessProgress(), model.progress.value)
    }

    @Test
    fun withoutAPasswordItIsTheChoiceBeforeAgain() {
        val core = FakeCore(overview(Access.ASK)).apply { isShared = true }
        val model = model(core)

        model.choose(Access.ASK_OR_PASSWORD)
        model.cancelPassword()

        assertEquals(AccessProgress(), model.progress.value)
        assertEquals(Access.ASK, core.overview.access.choice)
        assertTrue(core.calls.isEmpty())
    }

    @Test
    fun aNewPasswordKeepsTheChoice() {
        val core = FakeCore(overview(Access.ASK_OR_PASSWORD, isPasswordSet = true)).apply { isShared = true }
        val model = model(core)

        model.changePassword()
        model.savePassword("correct horse", "correct horse", canHear = true)

        assertEquals(listOf("access ASK_OR_PASSWORD correct horse"), core.calls)
    }

    @Test
    fun theTickInThePasswordSheetDecidesWhoMayHear() {
        val core = FakeCore(overview(Access.ONLY_PASSWORD, isPasswordSet = true)).apply { isShared = true }
        val model = model(core)

        model.changePassword()
        model.savePassword("correct horse", "correct horse", canHear = false)

        assertEquals(EVERYTHING.copy(hear = false), core.passwordRights)
    }

    @Test
    fun anotherChoiceKeepsWhatThePasswordAllows() {
        val core = FakeCore(overview(Access.ASK, isPasswordSet = true)).apply { isShared = true }

        model(core).choose(Access.ONLY_PASSWORD)

        assertEquals(EVERYTHING, core.passwordRights)
    }

    @Test
    fun turningItOffAlsoStopsTheServiceOfAndroid() {
        val core = FakeCore(overview(Access.ASK)).apply { isShared = true }

        model(core).turnOff()

        assertEquals(listOf("access NOBODY"), core.calls)
        assertEquals(1, stops)
    }

    @Test
    fun aProblemStopsTheServiceBecauseNobodyCanConnect() {
        val core = FakeCore().apply { problem = "The port is in use." }
        val model = model(core)

        model.choose(Access.ASK)
        model.start(PORTS)

        assertEquals(AccessProgress(problem = "The port is in use."), model.progress.value)
        assertEquals(1, stops)
    }

    @Test
    fun anAnswerOfAndroidThatNobodyWaitsForSharesNothing() {
        val core = FakeCore()
        val model = model(core)

        model.choose(Access.ASK)
        model.turnOff()
        core.calls.clear()
        model.start(PORTS)

        assertTrue(core.calls.isEmpty())
        assertEquals(2, stops)
    }

    private object StrictPasswords : Appearance(NoHandle) {
        override fun passwordProblem(
            password: String,
            repeated: String,
        ) = if (password == repeated) null else "The passwords differ."
    }

    private companion object {
        val PORTS =
            SharingPorts(
                video =
                    object : FrameSourceFactory {
                        override fun create(): FrameSource = error("Nobody watches here.")
                    },
                input =
                    object : InputSink {
                        override fun inject(
                            event: FfiInputEvent,
                            screenWidth: UInt,
                            screenHeight: UInt,
                        ) = Unit

                        override fun letGo(release: FfiInputEvent) = Unit
                    },
                sound =
                    object : SoundSource {
                        override fun start() = Unit

                        override fun nextSound() = ByteArray(0)

                        override fun stop() = Unit
                    },
                screen =
                    object : HostScreen {
                        override fun someoneAsks(
                            ask: Ask,
                            notice: Notice,
                        ) = Unit

                        override fun connected(
                            person: Person,
                            notice: Notice,
                        ) = Unit
                    },
            )
    }
}
