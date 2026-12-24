package com.crossdesk.android.viewer

import android.media.AudioDeviceInfo.TYPE_BUILTIN_SPEAKER
import android.media.AudioDeviceInfo.TYPE_HDMI
import android.media.AudioDeviceInfo.TYPE_REMOTE_SUBMIX
import android.media.AudioDeviceInfo.TYPE_WIRED_HEADPHONES
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class HeadphonesTest {
    private val headphones = Headphones()

    @Test
    fun withoutHeadphonesTheSoundGoesOffOnce() {
        assertFalse("there were none", headphones.areGone(areThere = false))
        assertFalse("they were plugged in", headphones.areGone(areThere = true))
        assertFalse("others took their place", headphones.areGone(areThere = true))
        assertTrue(headphones.areGone(areThere = false))
        assertFalse("the person switched the sound on again", headphones.areGone(areThere = false))
    }

    @Test
    fun whoeverSwitchesTheSoundOnWantsToHearIt() {
        headphones.areGone(areThere = true)
        headphones.forget()
        assertFalse(headphones.areGone(areThere = false))
    }

    @Test
    fun whatTakesThePlaceOfTheLoudspeakerCounts() {
        assertTrue(Headphones.areAmong(listOf(TYPE_BUILTIN_SPEAKER, TYPE_WIRED_HEADPHONES)))
        assertTrue("a screen with sound", Headphones.areAmong(listOf(TYPE_BUILTIN_SPEAKER, TYPE_HDMI)))
    }

    /** It is there while a visitor hears this phone. */
    @Test
    fun theWayToAVisitorDoesNotCount() {
        assertFalse(Headphones.areAmong(listOf(TYPE_BUILTIN_SPEAKER, TYPE_REMOTE_SUBMIX)))
    }
}
