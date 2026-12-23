package com.crossdesk.android.host

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FfiMouseButton

class GestureInputTest {
    private val hands = FakeHands()
    private var time = 1000L
    private val input = GestureInput(phone = { hands }, now = { time })

    private val press = FfiInputEvent.Button(FfiMouseButton.LEFT, true)
    private val release = FfiInputEvent.Button(FfiMouseButton.LEFT, false)

    private fun send(vararg events: FfiInputEvent) = events.forEach { input.inject(it, 1000u, 2000u) }

    @Test
    fun aDragIsDoneOnceTheButtonGoesUp() {
        send(FfiInputEvent.Pointer(0.5f, 0.5f), press)
        time += 300
        send(FfiInputEvent.Pointer(0.9f, 0.5f))
        assertTrue(hands.done.isEmpty())

        send(release)
        assertEquals(listOf("finger 500,1000 900,1000 900,1000 for 300 ms"), hands.done)
    }

    @Test
    fun aTouchThatWasStoppedIsNeverDone() {
        send(FfiInputEvent.Pointer(0.5f, 0.5f), press, FfiInputEvent.Pointer(0.9f, 0.5f))
        input.letGo(release)
        send(FfiInputEvent.Pointer(0.1f, 0.5f), release)

        assertTrue(hands.done.isEmpty())
    }

    @Test
    fun aKeyThatIsLetGoDoesNotStopTheTouchOfSomeoneElse() {
        send(FfiInputEvent.Pointer(0.5f, 0.5f), press)
        input.letGo(FfiInputEvent.Key(42u, false))
        send(release)

        assertEquals(listOf("finger 500,1000 500,1000 for 0 ms"), hands.done)
    }

    @Test
    fun aClickLandsInTheMiddleOfAPhoneThatWasTurned() {
        hands.screen = ScreenSize(2000, 1000, densityDpi = 420)
        // The screen is 500 pixels high there, 750 pixels below the edge of the picture.
        send(FfiInputEvent.Pointer(0.1f, 800f / 2000f), FfiInputEvent.Button(FfiMouseButton.RIGHT, true))

        assertEquals(listOf("finger 200,100 for 700 ms"), hands.done)
    }

    @Test
    fun theWheelNeverLeavesTheScreen() {
        send(FfiInputEvent.Pointer(0.5f, 0.99f), FfiInputEvent.Wheel(0, -1))

        assertEquals(listOf("finger 500,1980 500,1999 for 150 ms"), hands.done)
    }

    @Test
    fun aWheelThatTurnsOnlySidewaysTapsNowhere() {
        send(FfiInputEvent.Pointer(0.5f, 0.5f), FfiInputEvent.Wheel(1, 0))
        send(FfiInputEvent.Pointer(0.5f, 0f), FfiInputEvent.Wheel(0, 1))
        send(FfiInputEvent.Pointer(0.5f, 1f), FfiInputEvent.Wheel(0, -1))

        assertTrue(hands.done.isEmpty())
    }

    @Test
    fun theBorderBesideAPhoneThatWasTurnedDoesNothing() {
        hands.screen = ScreenSize(2000, 1000, densityDpi = 420)
        for (y in listOf(0.1f, 0.9f)) {
            send(FfiInputEvent.Pointer(0.5f, y), FfiInputEvent.Wheel(0, 1), FfiInputEvent.Wheel(0, -1))
            send(press, release, FfiInputEvent.Button(FfiMouseButton.RIGHT, true))
        }

        assertTrue(hands.done.isEmpty())
    }

    @Test
    fun aDragCanEndOnTheBorder() {
        hands.screen = ScreenSize(2000, 1000, densityDpi = 420)
        send(FfiInputEvent.Pointer(0.5f, 0.5f), press, FfiInputEvent.Pointer(0.5f, 0.9f), release)

        assertEquals(listOf("finger 1000,500 1000,999 1000,999 for 0 ms"), hands.done)
    }

    @Test
    fun backspaceRemovesOneCharacterOrOneEmoji() {
        assertEquals("caf", withoutLastCharacter("café"))
        assertEquals("a", withoutLastCharacter("a😀"))
        assertEquals("", withoutLastCharacter(""))
    }

    /** A phone of 1000 x 2000 pixels, held upright. */
    private class FakeHands : PhoneHands {
        val done = mutableListOf<String>()
        var screen = ScreenSize(1000, 2000, densityDpi = 420)

        override fun screen() = screen

        override fun stroke(
            points: List<ScreenPoint>,
            durationMs: Long,
        ) {
            val way = points.joinToString(" ") { (x, y) -> "${x.toInt()},${y.toInt()}" }
            done += "finger $way for $durationMs ms"
        }

        override fun press(phoneButton: Int) {
            done += "button $phoneButton"
        }

        override fun editFocusedText(change: (String) -> String) = Unit

        override fun pressEnter() = Unit
    }
}
