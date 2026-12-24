package com.crossdesk.android.files

import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import androidx.core.app.ServiceCompat
import com.crossdesk.android.host.ShareNotices
import com.crossdesk.android.runningApp

/**
 * Runs while Android's list of files is open. The list is another app, so without this Android would freeze ours after a moment,
 * and the session would end. It also runs while the screen is shared: the person can stop that at any moment.
 */
class ChoosingFilesService : Service() {
    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        val app = runningApp
        val device = intent?.getStringExtra(EXTRA_DEVICE)
        if (app == null || device == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        val notice = ShareNotices(this, app).choosingFiles(device)
        try {
            ServiceCompat.startForeground(this, ShareNotices.CHOOSING_ID, notice, ServiceInfo.FOREGROUND_SERVICE_TYPE_SHORT_SERVICE)
        } catch (_: RuntimeException) {
            // Android can refuse it for many reasons. Files can be chosen without it, the session may just not last as long.
            stopSelf()
        }
        return START_NOT_STICKY
    }

    /** Android 14+ allows it for about three minutes. If it does not stop then, Android reports the app as hanging. */
    override fun onTimeout(startId: Int) = stopSelf()

    companion object {
        private const val EXTRA_DEVICE = "device"

        /** Not as a service that has to show its notice: the list can close before it gets to that, and Android would end the app. */
        fun start(
            context: Context,
            device: String,
        ) {
            try {
                context.startService(Intent(context, ChoosingFilesService::class.java).putExtra(EXTRA_DEVICE, device))
            } catch (_: IllegalStateException) {
                // The app is not in front any more, so the list will not open either.
                return
            }
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, ChoosingFilesService::class.java))
        }
    }
}
