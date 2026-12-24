package com.crossdesk.android.host

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SoundSharingTest {
    private val scope = CoroutineScope(Dispatchers.Unconfined)
    private var questions = 0
    private var isAllowed = false
    private var isOn = false
    private val sharing = SoundSharing(isAllowed = { isAllowed }, isOn = { isOn }, turn = { isOn = it })

    init {
        scope.launch { sharing.questions.collect { questions++ } }
    }

    @After
    fun end() = scope.cancel()

    @Test
    fun androidIsAskedBeforeTheSoundIsShared() {
        sharing.share(true)
        assertEquals(1, questions)
        assertFalse(isOn)

        isAllowed = true
        sharing.answered(true)
        assertTrue(isOn)
    }

    @Test
    fun onceItIsAllowedNobodyIsAsked() {
        isAllowed = true

        sharing.share(true)
        assertTrue(isOn)
        sharing.share(false)
        assertFalse(isOn)

        assertEquals(0, questions)
    }

    @Test
    fun aSecondTapDoesNotAskAgain() {
        sharing.share(true)
        sharing.share(true)
        assertEquals(1, questions)
    }

    @Test
    fun aQuestionWithoutAnAnswerDoesNotStopTheNextTry() {
        sharing.share(true)
        sharing.lookAgain()
        sharing.share(true)
        assertEquals(2, questions)
    }

    @Test
    fun aRefusalIsShownUntilTheNextTry() {
        sharing.share(true)
        sharing.answered(false)
        assertTrue(sharing.isRefused.value)
        assertFalse(isOn)

        sharing.share(true)
        assertFalse(sharing.isRefused.value)
        assertEquals(2, questions)
    }

    @Test
    fun allowingItInAndroidsSettingsSwitchesItOn() {
        sharing.share(true)
        sharing.answered(false)

        isAllowed = true
        sharing.lookAgain()

        assertTrue(isOn)
        assertFalse(sharing.isRefused.value)
    }

    /** For example after "Only this time". */
    @Test
    fun whatAndroidTakesBackGoesOffAndSaysWhy() {
        isAllowed = true
        sharing.share(true)

        isAllowed = false
        sharing.lookAgain()

        assertFalse(isOn)
        assertTrue(sharing.isRefused.value)
    }

    @Test
    fun whoeverNeverSharedTheSoundHearsNothingOfIt() {
        sharing.lookAgain()

        assertFalse(sharing.isRefused.value)
        assertFalse(isOn)
        assertEquals(0, questions)
    }
}
