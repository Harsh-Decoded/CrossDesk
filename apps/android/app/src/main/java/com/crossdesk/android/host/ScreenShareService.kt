package com.crossdesk.android.host

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.IBinder
import androidx.core.app.NotificationCompat
import androidx.core.content.IntentCompat
import com.crossdesk.android.MainActivity
import com.crossdesk.android.R
import com.crossdesk.android.crossDesk
import uniffi.crossdesk_ffi.FfiException
import uniffi.crossdesk_ffi.FfiHostConfig
import uniffi.crossdesk_ffi.FfiHostSession
import uniffi.crossdesk_ffi.FrameSource
import uniffi.crossdesk_ffi.FrameSourceFactory
import kotlin.concurrent.thread

/**
 * Foreground service that shares the screen. Its notification stays visible for as long
 * as sharing is on and names everyone who is connected.
 */
class ScreenShareService : Service() {
    private var projection: MediaProjection? = null
    private var encoder: ScreenEncoder? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        if (intent?.action == ACTION_STOP) {
            stopSelf()
            return START_NOT_STICKY
        }
        val resultCode = intent?.getIntExtra(EXTRA_RESULT_CODE, 0) ?: 0
        val data = intent?.let { IntentCompat.getParcelableExtra(it, EXTRA_DATA, Intent::class.java) }
        if (data == null || projection != null) return START_NOT_STICKY

        createChannels()
        // Android 14+: the service must be in the foreground before the projection is created.
        startForeground(NOTIFICATION_ID, sharingNotification(emptyList()), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION)
        val manager = getSystemService(MediaProjectionManager::class.java)
        val mediaProjection = manager.getMediaProjection(resultCode, data) ?: return stopAndReturn()
        mediaProjection.registerCallback(
            object : MediaProjection.Callback() {
                override fun onStop() = stopSelf()
            },
            null,
        )
        projection = mediaProjection
        encoder = ScreenEncoder(mediaProjection, streamingSize())
        startHosting(intent.getIntExtra(EXTRA_PORT, DEFAULT_PORT))
        return START_NOT_STICKY
    }

    private fun stopAndReturn(): Int {
        stopSelf()
        return START_NOT_STICKY
    }

    private fun startHosting(port: Int) {
        val core = crossDesk
        val broker = ConsentBroker { request -> notifyRequest(request.viewer.name) }
        HostState.consent = broker
        val factory =
            object : FrameSourceFactory {
                override fun create(): FrameSource {
                    val active = encoder ?: throw FfiException.Failed("Screen sharing has stopped.")
                    if (active.inUse) throw FfiException.Failed("This phone is already shared with another device.")
                    return active
                }
            }
        val listener = HostState.listener(core) { sessions -> updateNotification(sessions) }
        thread(name = "crossdesk-start-hosting") {
            runCatching {
                core.startHosting(FfiHostConfig(port.toUShort(), true, true, true), factory, GestureInput(), broker, listener)
                HostState.setSharing(true)
            }.onFailure { stopSelf() }
        }
    }

    private fun streamingSize(): ScreenSize {
        val metrics = resources.displayMetrics
        val longest = maxOf(metrics.widthPixels, metrics.heightPixels)
        val scale = if (longest > MAX_EDGE) MAX_EDGE.toFloat() / longest else 1f
        fun even(value: Float) = (value.toInt() / 2) * 2
        return ScreenSize(even(metrics.widthPixels * scale), even(metrics.heightPixels * scale), metrics.densityDpi)
    }

    private fun createChannels() {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_SHARING, getString(R.string.channel_sharing), NotificationManager.IMPORTANCE_LOW),
        )
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL_REQUESTS, getString(R.string.channel_requests), NotificationManager.IMPORTANCE_HIGH),
        )
    }

    private fun openApp(): PendingIntent =
        PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)

    private fun sharingNotification(sessions: List<FfiHostSession>): Notification {
        val stop =
            PendingIntent.getService(
                this,
                1,
                Intent(this, ScreenShareService::class.java).setAction(ACTION_STOP),
                PendingIntent.FLAG_IMMUTABLE,
            )
        val title =
            when (sessions.size) {
                0 -> "Sharing is on"
                1 -> "${sessions.first().viewer.name} can see your screen"
                else -> "${sessions.size} people can see your screen"
            }
        return NotificationCompat
            .Builder(this, CHANNEL_SHARING)
            .setSmallIcon(R.mipmap.ic_launcher)
            .setContentTitle(title)
            .setContentText("Others on your network can ask to connect.")
            .setOngoing(true)
            .setContentIntent(openApp())
            .addAction(0, "Stop sharing", stop)
            .build()
    }

    private fun updateNotification(sessions: List<FfiHostSession>) {
        getSystemService(NotificationManager::class.java).notify(NOTIFICATION_ID, sharingNotification(sessions))
    }

    private fun notifyRequest(viewerName: String) {
        val notification =
            NotificationCompat
                .Builder(this, CHANNEL_REQUESTS)
                .setSmallIcon(R.mipmap.ic_launcher)
                .setContentTitle("$viewerName wants to connect")
                .setContentText("Open CrossDesk to allow or decline.")
                .setPriority(NotificationCompat.PRIORITY_HIGH)
                .setCategory(NotificationCompat.CATEGORY_CALL)
                .setAutoCancel(true)
                .setFullScreenIntent(openApp(), true)
                .setContentIntent(openApp())
                .build()
        getSystemService(NotificationManager::class.java).notify(REQUEST_NOTIFICATION_ID, notification)
    }

    override fun onDestroy() {
        crossDesk.stopHosting()
        HostState.setSharing(false)
        HostState.consent = null
        encoder?.close()
        projection?.stop()
        projection = null
        super.onDestroy()
    }

    companion object {
        const val EXTRA_RESULT_CODE = "result_code"
        const val EXTRA_DATA = "data"
        const val EXTRA_PORT = "port"
        const val DEFAULT_PORT = 46464
        private const val ACTION_STOP = "com.crossdesk.android.STOP_SHARING"
        private const val CHANNEL_SHARING = "sharing"
        private const val CHANNEL_REQUESTS = "requests"
        private const val NOTIFICATION_ID = 1
        private const val REQUEST_NOTIFICATION_ID = 2
        private const val MAX_EDGE = 1920

        fun start(
            context: Context,
            resultCode: Int,
            data: Intent,
        ) {
            val intent =
                Intent(context, ScreenShareService::class.java)
                    .putExtra(EXTRA_RESULT_CODE, resultCode)
                    .putExtra(EXTRA_DATA, data)
            context.startForegroundService(intent)
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, ScreenShareService::class.java))
        }
    }
}
