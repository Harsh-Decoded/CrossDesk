package com.crossdesk.android

import android.view.KeyEvent
import com.crossdesk.android.viewer.KeyMap
import com.crossdesk.android.viewer.RemoteGeometry
import com.crossdesk.android.viewer.authMethodFor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiAuthMethod

class ViewerLogicTest {
    @Test
    fun fitsWidePictureIntoTallView() {
        val picture = RemoteGeometry.fit(1080f, 2000f, 1920f, 1080f)
        assertEquals(1080f, picture.width, 0.01f)
        assertEquals(607.5f, picture.height, 0.01f)
        assertEquals((2000f - 607.5f) / 2f, picture.top, 0.01f)
    }

    @Test
    fun mapsAndClampsTouches() {
        val picture = RemoteGeometry.fit(100f, 100f, 100f, 100f)
        assertEquals(0.5f to 0.25f, RemoteGeometry.toRemote(50f, 25f, picture))
        assertEquals(1f to 0f, RemoteGeometry.toRemote(500f, -5f, picture))
    }

    @Test
    fun mapsKeysToEvdev() {
        assertEquals(30, KeyMap.toEvdev(KeyEvent.KEYCODE_A))
        assertEquals(11, KeyMap.toEvdev(KeyEvent.KEYCODE_0))
        assertEquals(59, KeyMap.toEvdev(KeyEvent.KEYCODE_F1))
        assertEquals(88, KeyMap.toEvdev(KeyEvent.KEYCODE_F12))
        assertEquals(28, KeyMap.toEvdev(KeyEvent.KEYCODE_ENTER))
        assertNull(KeyMap.toEvdev(KeyEvent.KEYCODE_VOLUME_UP))
    }

    @Test
    fun passwordDecidesHowToSignIn() {
        assertEquals(FfiAuthMethod.ATTENDED, authMethodFor(""))
        assertEquals(FfiAuthMethod.PASSWORD, authMethodFor("correct horse"))
    }

    @Test
    fun phonesGetPhoneButtons() {
        assertTrue(KeyMap.isPhone("android"))
        assertTrue(KeyMap.isPhone("ios"))
        assertFalse(KeyMap.isPhone("windows"))
        assertEquals(listOf(158), KeyMap.phoneBack.evdevs)
    }
}
