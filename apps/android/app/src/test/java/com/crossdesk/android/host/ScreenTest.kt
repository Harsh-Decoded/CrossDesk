package com.crossdesk.android.host

import org.junit.Assert.assertEquals
import org.junit.Test

/** The phone of these tests has 1080 x 2400 pixels, so others get pictures of 864 x 1920. */
class ScreenTest {
    private val upright = ScreenSize(1080, 2400, densityDpi = 420)
    private val sideways = ScreenSize(2400, 1080, densityDpi = 420)

    @Test
    fun aPictureIsSmallEnoughAndHasEvenEdges() {
        assertEquals(ScreenSize(864, 1920, 420), upright.forStreaming())
        assertEquals(ScreenSize(1920, 864, 420), sideways.forStreaming())
        assertEquals(ScreenSize(720, 1520, 320), ScreenSize(720, 1521, 320).forStreaming())
    }
}
