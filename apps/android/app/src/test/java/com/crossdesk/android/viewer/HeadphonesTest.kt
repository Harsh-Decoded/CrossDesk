package com.crossdesk.android.viewer

import android.media.AudioDeviceInfo.TYPE_BLUETOOTH_A2DP
import android.media.AudioDeviceInfo.TYPE_BUILTIN_SPEAKER
import android.media.AudioDeviceInfo.TYPE_HDMI
import android.media.AudioDeviceInfo.TYPE_REMOTE_SUBMIX
import android.media.AudioDeviceInfo.TYPE_WIRED_HEADPHONES
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class HeadphonesTest {
    @Test
    fun withoutHeadphonesTheLoudspeakerIsLeft() {
        assertTrue(Headphones.areGone(gone = listOf(TYPE_WIRED_HEADPHONES), left = listOf(TYPE_BUILTIN_SPEAKER)))
    }

    @Test
    fun otherHeadphonesGoOn() {
        val left = listOf(TYPE_BUILTIN_SPEAKER, TYPE_BLUETOOTH_A2DP)
        assertFalse(Headphones.areGone(gone = listOf(TYPE_WIRED_HEADPHONES), left = left))
    }

    @Test
    fun aScreenWithSoundCountsToo() {
        assertTrue(Headphones.areGone(gone = listOf(TYPE_HDMI), left = listOf(TYPE_BUILTIN_SPEAKER)))
    }

    /** For example when a visitor stops hearing this phone. */
    @Test
    fun whatNobodyListensToDoesNotCount() {
        assertFalse(Headphones.areGone(gone = listOf(TYPE_REMOTE_SUBMIX), left = listOf(TYPE_BUILTIN_SPEAKER)))
    }
}
