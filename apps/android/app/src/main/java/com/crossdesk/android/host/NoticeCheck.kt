package com.crossdesk.android.host

import android.app.NotificationManager
import android.content.Context
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Whether the person switched the notices of this app off in Android. Then nothing outside the app shows who is
 * connected. Android does not say when that changes, so the app looks again each time it comes to the front.
 */
class NoticeCheck(
    private val areShown: () -> Boolean,
) {
    private val _areOff = MutableStateFlow(!areShown())
    val areOff: StateFlow<Boolean> = _areOff.asStateFlow()

    fun lookAgain() {
        _areOff.value = !areShown()
    }
}

/** All of the app can be switched off, or one kind of notice. [channels] has the importance of each kind. */
fun areNoticesShown(
    isAppAllowed: Boolean,
    channels: List<Int>,
) = isAppAllowed && NotificationManager.IMPORTANCE_NONE !in channels

fun noticeCheck(context: Context): NoticeCheck {
    val manager = context.getSystemService(NotificationManager::class.java)
    return NoticeCheck {
        // The channels are made when the screen is shared for the first time.
        val channels = ShareNotices.CHANNELS.mapNotNull { manager.getNotificationChannel(it)?.importance }
        areNoticesShown(manager.areNotificationsEnabled(), channels)
    }
}
