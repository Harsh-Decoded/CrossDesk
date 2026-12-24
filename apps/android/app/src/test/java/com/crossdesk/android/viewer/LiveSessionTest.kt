package com.crossdesk.android.viewer

import com.crossdesk.android.FakeCore
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.Quality

class LiveSessionTest {
    private val core = FakeCore()
    private val session = FakeSession()
    private val saved = mutableListOf<InputMode>()
    private val headphones = Headphones()
    private val live = LiveSession(core, session, PictureFeed(), InputModeChoice(InputMode.MOUSE) { saved += it }, headphones)

    @Test
    fun startsWithTheMainScreenAndTheSharedClipboard() {
        val tools = live.tools.value

        assertEquals(4u, tools.screenId)
        assertEquals(Quality.BALANCED, tools.quality)
        assertTrue(tools.sharesClipboard)
        assertFalse(tools.showsKeys)
    }

    @Test
    fun tellsTheOtherDeviceWhatIsChosen() {
        live.pickQuality(Quality.SHARP)
        live.pickScreen(3u)
        live.shareClipboard(false)

        assertEquals(listOf("quality SHARP", "screen 3", "clipboard false"), session.calls)
        assertEquals(3u, live.tools.value.screenId)
        assertFalse(live.tools.value.sharesClipboard)
    }

    @Test
    fun switchesTheSoundOffAndOn() {
        assertTrue(live.tools.value.hearsSound)

        live.hearSound(false)
        assertFalse(live.tools.value.hearsSound)

        live.hearSound(true)
        assertEquals(listOf("sound false", "sound true"), session.calls)
    }

    @Test
    fun switchedOnTheSoundMayComeOutOfTheLoudspeaker() {
        headphones.areGone(areThere = true)

        live.hearSound(true)

        assertFalse(headphones.areGone(areThere = false))
    }

    @Test
    fun hidesTheOtherPointerNowAndInLaterSessions() {
        assertEquals(true, live.tools.value.showsPointer)

        live.showPointer(false)

        assertEquals(listOf("pointer false"), core.calls)
        assertEquals(false, live.tools.value.showsPointer)
    }

    @Test
    fun theModeIsKeptForTheNextSession() {
        live.swapMode()
        assertEquals(InputMode.TOUCH, live.input.state.value.mode)

        live.swapMode()
        assertEquals(listOf(InputMode.TOUCH, InputMode.MOUSE), saved)
    }

    @Test
    fun closingTheExtraKeysLetsGoOfTheHeldOnes() {
        live.flipKeys()
        live.keys.toggle(ModifierKey.CTRL)
        live.flipKeys()

        assertFalse(live.keys.hasHeldModifiers)
    }

    @Test
    fun aKeyForASessionThatIsOverIsLost() {
        session.isOver = true
        live.send(FfiInputEvent.Key(30u, true))

        assertTrue(session.sent.isEmpty())
    }
}
