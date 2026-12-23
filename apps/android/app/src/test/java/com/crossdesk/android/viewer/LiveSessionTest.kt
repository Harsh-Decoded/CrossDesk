package com.crossdesk.android.viewer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.Quality

class LiveSessionTest {
    private val session = FakeSession()
    private val saved = mutableListOf<InputMode>()
    private val live = LiveSession(session, PictureFeed(), InputModeChoice(InputMode.MOUSE) { saved += it })

    @Test
    fun startsWithTheFirstScreenAndTheSharedClipboard() {
        val tools = live.tools.value

        assertEquals(3u, tools.screenId)
        assertEquals(Quality.BALANCED, tools.quality)
        assertTrue(tools.sharesClipboard)
        assertFalse(tools.showsKeys)
    }

    @Test
    fun tellsTheOtherDeviceWhatIsChosen() {
        live.pickQuality(Quality.SHARP)
        live.pickScreen(4u)
        live.shareClipboard(false)

        assertEquals(listOf("quality SHARP", "screen 4", "clipboard false"), session.calls)
        assertEquals(4u, live.tools.value.screenId)
        assertFalse(live.tools.value.sharesClipboard)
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
