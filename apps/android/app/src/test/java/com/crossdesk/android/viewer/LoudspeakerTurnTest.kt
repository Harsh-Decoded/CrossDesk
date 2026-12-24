package com.crossdesk.android.viewer

import android.media.AudioManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class LoudspeakerTurnTest {
    private var losses = 0
    private val turn = LoudspeakerTurn { losses++ }

    @Test
    fun aCallPausesTheSoundAndItComesBackByItself() {
        turn.take { AudioManager.AUDIOFOCUS_REQUEST_GRANTED }
        assertTrue(turn.isOurs)

        turn.changed(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT)
        assertFalse(turn.isOurs)
        turn.changed(AudioManager.AUDIOFOCUS_GAIN)
        assertTrue(turn.isOurs)

        assertEquals(0, losses)
    }

    @Test
    fun duringACallTheSoundWaitsForItsEnd() {
        turn.take { AudioManager.AUDIOFOCUS_REQUEST_DELAYED }
        assertFalse(turn.isOurs)

        turn.changed(AudioManager.AUDIOFOCUS_GAIN)
        assertTrue(turn.isOurs)
    }

    @Test
    fun aNoOfAndroidIsAProblem() {
        assertThrows(IllegalStateException::class.java) { turn.take { AudioManager.AUDIOFOCUS_REQUEST_FAILED } }
        assertFalse(turn.isOurs)
    }

    @Test
    fun theVoiceOfAMapDoesNotStopTheSound() {
        turn.take { AudioManager.AUDIOFOCUS_REQUEST_GRANTED }

        turn.changed(AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK)

        assertTrue(turn.isOurs)
    }

    @Test
    fun anotherAppThatPlaysTakesTheSoundAwayForGood() {
        turn.take { AudioManager.AUDIOFOCUS_REQUEST_GRANTED }

        turn.changed(AudioManager.AUDIOFOCUS_LOSS)

        assertFalse(turn.isOurs)
        assertEquals(1, losses)
    }
}
