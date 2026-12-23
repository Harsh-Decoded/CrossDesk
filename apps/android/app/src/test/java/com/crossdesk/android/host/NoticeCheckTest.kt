package com.crossdesk.android.host

import android.app.NotificationManager.IMPORTANCE_HIGH
import android.app.NotificationManager.IMPORTANCE_LOW
import android.app.NotificationManager.IMPORTANCE_NONE
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class NoticeCheckTest {
    @Test
    fun noticesAreShownOnlyIfTheAppAndEachKindAreAllowed() {
        assertTrue(areNoticesShown(isAppAllowed = true, channels = listOf(IMPORTANCE_LOW, IMPORTANCE_HIGH)))
        assertTrue(areNoticesShown(isAppAllowed = true, channels = emptyList()))
        assertFalse(areNoticesShown(isAppAllowed = false, channels = listOf(IMPORTANCE_LOW, IMPORTANCE_HIGH)))
        assertFalse(areNoticesShown(isAppAllowed = true, channels = listOf(IMPORTANCE_LOW, IMPORTANCE_NONE)))
    }

    @Test
    fun aChangeInAndroidsSettingsCountsOnceTheAppIsBack() {
        var areShown = false
        val check = NoticeCheck { areShown }
        assertTrue(check.areOff.value)

        areShown = true
        check.lookAgain()
        assertFalse(check.areOff.value)
    }
}
