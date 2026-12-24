package com.crossdesk.android

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Intent
import android.content.pm.PackageManager
import android.media.projection.MediaProjectionConfig
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.view.MotionEvent
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.core.content.ContextCompat
import com.crossdesk.android.files.ChoosingFilesService
import com.crossdesk.android.files.ChosenFiles
import com.crossdesk.android.host.ScreenShareService
import com.crossdesk.android.look.AppLook
import com.crossdesk.android.look.BrandTheme
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.AppModels
import com.crossdesk.android.ui.CrossDeskApp
import com.crossdesk.android.ui.StartProblemPage
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.MeasuredRoom
import com.crossdesk.android.ui.parts.Room
import com.crossdesk.android.ui.session.RemoteVideo

/** Every kind of file. */
private const val EVERY_KIND = "*/*"
private const val ANDROID_17 = 37

class MainActivity : ComponentActivity() {
    private val model: MainViewModel by viewModels()
    private val phone by lazy { ThisActivity(this, { askForNotices() }, { device -> openFileList(device) }) }

    private val askToShare =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            val data = result.data
            if (result.resultCode == RESULT_OK && data != null) {
                ScreenShareService.start(this, result.resultCode, data)
            } else {
                model.models?.access?.refused()
            }
        }

    private val askForNotices = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    private val chooseFiles =
        registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { chosen ->
            ChoosingFilesService.stop(this)
            val files = ChosenFiles(applicationContext.contentResolver)
            if (chosen.isNotEmpty()) model.models?.sessions?.offerFiles { files.lookAt(chosen) }
        }

    private val askForSound =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { isAllowed ->
            model.models?.soundSharing?.answered(isAllowed)
        }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        // The bars have the colours of the pages, so Android must not put a veil over them.
        window.isNavigationBarContrastEnforced = false
        setContent { MeasuredRoom { room -> Content(room) } }
    }

    override fun onStart() {
        super.onStart()
        model.models?.visiblePages?.started()
    }

    override fun onResume() {
        super.onResume()
        model.models?.notices?.lookAgain()
        model.models?.soundSharing?.lookAgain()
    }

    /** Nobody hears another device whose session is not on the screen. Turning the phone does not count. */
    override fun onStop() {
        model.models?.visiblePages?.stopped(isBuiltAgain = isChangingConfigurations)
        super.onStop()
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        if (!phone.questionGuard.refuses(event)) return super.dispatchTouchEvent(event)
        // Whatever the finger had begun ends without an effect.
        val end = MotionEvent.obtain(event).apply { action = MotionEvent.ACTION_CANCEL }
        super.dispatchTouchEvent(end)
        end.recycle()
        return true
    }

    @Composable
    private fun Content(room: Room) {
        val models = model.models
        val start = model.start
        when {
            models != null -> {
                CrossDeskApp(models, room, phone) { session, modifier -> RemoteVideo(session, modifier) }
                AsksAndroid(models)
            }
            start is AppStart.Failed -> StartProblem(start, room)
        }
    }

    @Composable
    private fun StartProblem(
        start: AppStart.Failed,
        room: Room,
    ) {
        val look = AppLook(start.brand, isSystemInDarkTheme())
        BrandTheme(look) {
            CompositionLocalProvider(LocalRoom provides room) {
                Box(Modifier.fillMaxSize().background(look.roles.page.color)) { StartProblemPage(start.message) }
            }
        }
    }

    /** The questions that only Android can ask. */
    @Composable
    private fun AsksAndroid(models: AppModels) {
        LaunchedEffect(models) {
            models.access.questions.collect {
                askForNotices()
                val sharesSound = models.overviews.overview.value.settings.shareSound
                askToShare.launch(questionForTheScreen(sharesSound))
            }
        }
        LaunchedEffect(models) {
            models.soundSharing.questions.collect { askForSound.launch(Manifest.permission.RECORD_AUDIO) }
        }
    }

    /**
     * Always about the whole screen: with a single app, the taps of a visitor would land in another one. From
     * Android 17 on an app also says that it wants the sound.
     */
    private fun questionForTheScreen(sharesSound: Boolean): Intent {
        val projection = getSystemService(MediaProjectionManager::class.java)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) return projection.createScreenCaptureIntent()
        if (Build.VERSION.SDK_INT < ANDROID_17 || !sharesSound) {
            return projection.createScreenCaptureIntent(MediaProjectionConfig.createConfigForDefaultDisplay())
        }
        val withSound =
            MediaProjectionConfig
                .Builder()
                .setSourceEnabled(MediaProjectionConfig.PROJECTION_SOURCE_DISPLAY, true)
                .setAudioRequested(true)
                .build()
        return projection.createScreenCaptureIntent(withSound)
    }

    private fun openFileList(device: String) {
        ChoosingFilesService.start(this, device)
        try {
            chooseFiles.launch(arrayOf(EVERY_KIND))
        } catch (_: ActivityNotFoundException) {
            // No phone is without this list, but a changed Android can be.
            ChoosingFilesService.stop(this)
        }
    }

    /** Without them nobody sees who asks to connect while another app is open. */
    private fun askForNotices() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return
        val permission = Manifest.permission.POST_NOTIFICATIONS
        if (ContextCompat.checkSelfPermission(this, permission) != PackageManager.PERMISSION_GRANTED) {
            askForNotices.launch(permission)
        }
    }
}
