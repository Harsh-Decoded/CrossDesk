package com.crossdesk.android.host

import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.IBinder
import androidx.core.content.IntentCompat
import com.crossdesk.android.RunningApp
import com.crossdesk.android.runningApp
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import uniffi.crossdesk_ffi.Ask
import uniffi.crossdesk_ffi.FrameSource
import uniffi.crossdesk_ffi.FrameSourceFactory
import uniffi.crossdesk_ffi.HostScreen
import uniffi.crossdesk_ffi.Notice
import uniffi.crossdesk_ffi.Person

/**
 * Runs as long as others can reach this phone. Its notice says so all the time, and names who is
 * connected.
 */
class ScreenShareService : Service() {
    private val scope = MainScope()
    private lateinit var notices: ShareNotices
    private var projection: MediaProjection? = null
    private var encoder: ScreenEncoder? = null
    private var sound: SoundRecorder? = null

    private val stoppedByAndroid =
        object : MediaProjection.Callback() {
            override fun onStop() {
                notices.showStoppedByAndroid()
                stopSelf()
            }
        }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(
        intent: Intent?,
        flags: Int,
        startId: Int,
    ): Int {
        val app = runningApp
        when {
            app == null || intent == null -> stopSelf()
            intent.action == TURN_OFF -> app.access.turnOff()
            intent.action == END_EVERYONE -> app.core.endEveryone()
            else -> share(app, intent)
        }
        return START_NOT_STICKY
    }

    private fun share(
        app: RunningApp,
        answer: Intent,
    ) {
        if (!::notices.isInitialized) {
            notices = ShareNotices(this, app)
            follow(app)
        }
        notices.removeStoppedByAndroid()
        // Android 14+: the service must be in the foreground before the projection is created.
        val people = app.overviews.overview.value.people
        startForeground(ShareNotices.LASTING_ID, notices.lasting(people), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION)
        stopProjection()
        val ports = startProjection(app, answer)
        if (ports == null) {
            app.access.refused()
            stopSelf()
            return
        }
        app.access.start(ports)
    }

    private fun startProjection(
        app: RunningApp,
        answer: Intent,
    ): SharingPorts? {
        val data = IntentCompat.getParcelableExtra(answer, EXTRA_DATA, Intent::class.java) ?: return null
        val manager = getSystemService(MediaProjectionManager::class.java)
        val allowed = manager.getMediaProjection(answer.getIntExtra(EXTRA_RESULT_CODE, 0), data) ?: return null
        // Android 14+: without a callback there is no picture.
        allowed.registerCallback(stoppedByAndroid, null)
        projection = allowed
        val size = realScreen(this).forStreaming()
        val display = mirror(allowed, size) ?: return null
        val picture = ScreenEncoder(display, size).also { encoder = it }
        val played = SoundRecorder(allowed).also { sound = it }
        return SharingPorts(OneSource(picture), GestureInput(), played, Requests { showRequest(app, it) })
    }

    /**
     * Android 14+ allows one display for each answer of the person, and only within five minutes. The first visitor
     * can come much later, so the display is made now and gets a surface only while somebody watches.
     */
    private fun mirror(
        allowed: MediaProjection,
        size: ScreenSize,
    ): VirtualDisplay? {
        val flags = DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR
        return try {
            allowed.createVirtualDisplay("CrossDesk", size.width, size.height, size.densityDpi, flags, null, null, null)
        } catch (_: SecurityException) {
            // The person can stop it in Android's status bar at any moment.
            null
        }
    }

    /** Keeps the notices true. */
    private fun follow(app: RunningApp) {
        val overview = app.overviews.overview
        scope.launch {
            overview.map { it.people }.distinctUntilChanged().collect(notices::showLasting)
        }
        scope.launch {
            overview.map { it.ask }.distinctUntilChanged().collect { ask -> if (ask == null) notices.removeRequest() }
        }
        scope.launch {
            val canAnyoneType = overview.map { it.people.persons.any { person -> person.rights.control } }
            canAnyoneType.distinctUntilChanged().collect { if (!it) RemoteControlService.instance?.forgetPassword() }
        }
    }

    /** Whoever asks can give up at once. Then nothing would remove the notice, so it is not shown. */
    private fun showRequest(
        app: RunningApp,
        notice: Notice,
    ) {
        scope.launch {
            app.overviews.renew()
            if (app.overviews.overview.value.ask != null) notices.showRequest(notice)
        }
    }

    private fun stopProjection() {
        encoder?.close()
        encoder = null
        sound?.close()
        sound = null
        // It was not Android that stopped it.
        projection?.unregisterCallback(stoppedByAndroid)
        projection?.stop()
        projection = null
    }

    override fun onDestroy() {
        scope.cancel()
        runningApp?.core?.stopSharing()
        RemoteControlService.instance?.forgetPassword()
        stopProjection()
        if (::notices.isInitialized) notices.removeRequest()
        super.onDestroy()
    }

    companion object {
        const val TURN_OFF = "com.crossdesk.android.TURN_OFF"
        const val END_EVERYONE = "com.crossdesk.android.END_EVERYONE"
        private const val EXTRA_RESULT_CODE = "result_code"
        private const val EXTRA_DATA = "data"

        /** [resultCode] and [data] are Android's answer that the screen may be shared. */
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

/** Everyone sees the same capture. The core starts it for the first one and stops it after the last. */
private class OneSource(
    private val source: ScreenEncoder,
) : FrameSourceFactory {
    override fun create(): FrameSource = source
}

/** Brings the question to someone who is in another app. The app itself shows it from the overview. */
private class Requests(
    private val show: (Notice) -> Unit,
) : HostScreen {
    override fun someoneAsks(
        ask: Ask,
        notice: Notice,
    ) = show(notice)

    /** The lasting notice already says who is there. */
    override fun connected(
        person: Person,
        notice: Notice,
    ) = Unit
}
