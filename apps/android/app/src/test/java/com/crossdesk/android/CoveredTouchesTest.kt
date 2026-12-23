package com.crossdesk.android

import android.view.MotionEvent.ACTION_DOWN
import android.view.MotionEvent.ACTION_MOVE
import android.view.MotionEvent.ACTION_UP
import android.view.MotionEvent.FLAG_WINDOW_IS_OBSCURED
import android.view.MotionEvent.FLAG_WINDOW_IS_PARTIALLY_OBSCURED
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CoveredTouchesTest {
    private val touches = CoveredTouches()

    @Test
    fun aWindowOverTheFingerOrBesideItCoversTheTouch() {
        assertTrue(touches.isCovered(ACTION_DOWN, FLAG_WINDOW_IS_OBSCURED))
        assertTrue(touches.isCovered(ACTION_DOWN, FLAG_WINDOW_IS_PARTIALLY_OBSCURED))
        assertFalse(touches.isCovered(ACTION_DOWN, flags = 0))
    }

    @Test
    fun aTouchStaysCoveredToItsEnd() {
        assertFalse(touches.isCovered(ACTION_DOWN, flags = 0))
        assertTrue(touches.isCovered(ACTION_MOVE, FLAG_WINDOW_IS_PARTIALLY_OBSCURED))
        assertTrue(touches.isCovered(ACTION_UP, flags = 0))

        assertFalse(touches.isCovered(ACTION_DOWN, flags = 0))
        assertFalse(touches.isCovered(ACTION_UP, flags = 0))
    }
}
