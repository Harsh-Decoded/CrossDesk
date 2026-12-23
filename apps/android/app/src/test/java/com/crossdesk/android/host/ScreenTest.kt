package com.crossdesk.android.host

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The phone of these tests has 1080 x 2400 pixels, so others get pictures of 864 x 1920. */
class ScreenTest {
    private val upright = ScreenSize(1080, 2400, densityDpi = 420)
    private val sideways = ScreenSize(2400, 1080, densityDpi = 420)

    /** Where a click lands that is meant for a point of the screen, seen in the middle of the picture. */
    private fun ScreenSize.clickOn(
        x: Float,
        y: Float,
        picture: ScreenSize,
    ): ScreenPoint {
        val scale = minOf(picture.width.toFloat() / width, picture.height.toFloat() / height)
        val left = (picture.width - width * scale) / 2
        val top = (picture.height - height * scale) / 2
        return pointAt((left + x * scale) / picture.width, (top + y * scale) / picture.height, picture.width, picture.height)
    }

    private fun assertLands(
        x: Float,
        y: Float,
        point: ScreenPoint,
    ) {
        assertEquals(x, point.x, 0.5f)
        assertEquals(y, point.y, 0.5f)
    }

    @Test
    fun aPictureIsSmallEnoughAndHasEvenEdges() {
        assertEquals(ScreenSize(864, 1920, 420), upright.forStreaming())
        assertEquals(ScreenSize(1920, 864, 420), sideways.forStreaming())
        assertEquals(ScreenSize(720, 1520, 320), ScreenSize(720, 1521, 320).forStreaming())
    }

    @Test
    fun aClickLandsWhereItIsMeantToBesideTheBarsToo() {
        val picture = upright.forStreaming()

        assertLands(540f, 1200f, upright.pointAt(0.5f, 0.5f, 864, 1920))
        assertLands(500f, 40f, upright.clickOn(500f, 40f, picture))
        assertLands(540f, 2340f, upright.clickOn(540f, 2340f, picture))
        assertLands(0f, 0f, upright.pointAt(0f, 0f, 864, 1920))
        assertLands(1079f, 2399f, upright.pointAt(1f, 1f, 864, 1920))
    }

    @Test
    fun aClickLandsWhereItIsMeantToAfterThePhoneWasTurned() {
        assertLands(100f, 100f, sideways.clickOn(100f, 100f, upright.forStreaming()))
        assertLands(2300f, 1000f, sideways.clickOn(2300f, 1000f, upright.forStreaming()))
        assertLands(100f, 2300f, upright.clickOn(100f, 2300f, sideways.forStreaming()))
    }

    /** The picture of this phone is 910 x 1920, so 1 and a half pixels stay empty on both sides. */
    @Test
    fun theOutermostPixelsBelongToTheScreen() {
        val phone = ScreenSize(1080, 2280, densityDpi = 420)
        val picture = phone.forStreaming()

        for ((x, y) in listOf(0f to 0f, 1f to 0f, 0f to 1f, 1f to 1f)) {
            assertTrue(phone.isAt(x, y, picture.width, picture.height))
        }
        assertTrue(sideways.isAt(0f, 0.5f, 864, 1920))
        assertFalse(sideways.isAt(0.5f, 0.39f, 864, 1920))
        assertFalse(sideways.isAt(0.5f, 0.61f, 864, 1920))
    }

    @Test
    fun aPointOnTheEmptyBorderIsTheEdgeOfTheScreen() {
        assertLands(1200f, 0f, sideways.pointAt(0.5f, 0.1f, 864, 1920))
        assertLands(1200f, 1079f, sideways.pointAt(0.5f, 0.9f, 864, 1920))
    }
}
