package com.crossdesk.android.host

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import com.crossdesk.android.MainActivity
import com.crossdesk.android.R
import com.crossdesk.android.RunningApp
import uniffi.crossdesk_ffi.Notice
import uniffi.crossdesk_ffi.People

/** What Android shows for the app: the lasting notice, someone who asks, the end of the sharing, and that files are chosen. */
class ShareNotices(
    private val context: Context,
    private val app: RunningApp,
) {
    private val manager = context.getSystemService(NotificationManager::class.java)
    private val icons = NoticeIcons(context, app.brand)

    init {
        createChannel(SHARING, R.string.channel_sharing, NotificationManager.IMPORTANCE_LOW)
        createChannel(REQUESTS, R.string.channel_requests, NotificationManager.IMPORTANCE_HIGH)
        createChannel(CHOOSING, R.string.channel_choosing, NotificationManager.IMPORTANCE_LOW)
    }

    private fun createChannel(
        id: String,
        name: Int,
        importance: Int,
    ) = manager.createNotificationChannel(NotificationChannel(id, context.getString(name), importance))

    /** It stays as long as others can reach this phone. Its button ends sessions, or turns it off. */
    fun lasting(people: People): Notification {
        val count = people.persons.size
        val notice = app.appearance.lastingNotice(people)
        val button = if (count == 0) ScreenShareService.TURN_OFF else ScreenShareService.END_EVERYONE
        val icon = if (count == 0) icons.company() else icons.people(count)
        return builder(SHARING, notice)
            .setSmallIcon(icon.asIcon)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .addAction(0, notice.action, toService(button))
            .apply {
                if (count > 0) {
                    setColor(
                        app.brand.look.light.live
                            .toInt(),
                    )
                }
            }.build()
    }

    fun showLasting(people: People) = manager.notify(LASTING_ID, lasting(people))

    fun showRequest(notice: Notice) {
        val notification =
            builder(REQUESTS, notice)
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setCategory(NotificationCompat.CATEGORY_CALL)
                .setAutoCancel(true)
                .build()
        manager.notify(REQUEST_ID, notification)
    }

    fun removeRequest() = manager.cancel(REQUEST_ID)

    fun showStoppedByAndroid() {
        val notification = builder(SHARING, app.appearance.stoppedByAndroidNotice()).setAutoCancel(true).build()
        manager.notify(STOPPED_ID, notification)
    }

    fun removeStoppedByAndroid() = manager.cancel(STOPPED_ID)

    /** It stays as long as Android's list of files is open. */
    fun choosingFiles(device: String): Notification {
        val notice = app.appearance.choosingFilesNotice(device)
        return builder(CHOOSING, notice).setOngoing(true).build()
    }

    private fun builder(
        channel: String,
        notice: Notice,
    ) = NotificationCompat
        .Builder(context, channel)
        .setSmallIcon(icons.company().asIcon)
        .setContentTitle(notice.title)
        .setContentText(notice.text)
        .setContentIntent(toApp())

    private fun toApp() = PendingIntent.getActivity(context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)

    private fun toService(action: String) =
        PendingIntent.getService(
            context,
            0,
            Intent(context, ScreenShareService::class.java).setAction(action),
            PendingIntent.FLAG_IMMUTABLE,
        )

    companion object {
        const val LASTING_ID = 1
        private const val REQUEST_ID = 2
        private const val STOPPED_ID = 3
        const val CHOOSING_ID = 4
        private const val SHARING = "sharing"
        private const val REQUESTS = "requests"
        private const val CHOOSING = "choosing"

        /** Without these, nobody sees what others do with this phone. */
        val CHANNELS = listOf(SHARING, REQUESTS)
    }
}
