package com.crossdesk.android

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.core.content.ContextCompat
import androidx.lifecycle.lifecycleScope
import com.crossdesk.android.host.HostState
import com.crossdesk.android.host.RemoteControlService
import com.crossdesk.android.host.ScreenShareService
import com.crossdesk.android.ui.ConsentDialog
import com.crossdesk.android.ui.CrossDeskTheme
import com.crossdesk.android.ui.HomeActions
import com.crossdesk.android.ui.HomeScreen
import com.crossdesk.android.ui.LiveBanner
import com.crossdesk.android.ui.SessionScreen
import com.crossdesk.android.ui.SharingStatus
import com.crossdesk.android.viewer.ViewerState
import com.crossdesk.android.viewer.ViewerViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : ComponentActivity() {
    private val viewer: ViewerViewModel by viewModels()
    private var remoteControlOn by mutableStateOf(false)
    private var unattended by mutableStateOf(false)
    private var notice by mutableStateOf<String?>(null)

    private val askToShare =
        registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { result ->
            val data = result.data
            if (result.resultCode == RESULT_OK && data != null) {
                ScreenShareService.start(this, result.resultCode, data)
            } else {
                notice = "Screen sharing was not allowed."
            }
        }

    private val askForNotifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { CrossDeskTheme { App() } }
    }

    override fun onResume() {
        super.onResume()
        remoteControlOn = RemoteControlService.instance != null
        unattended = crossDesk.hasUnattendedPassword()
    }

    @Composable
    private fun App() {
        val state by viewer.state.collectAsState()
        val viewerMessage by viewer.message.collectAsState()
        val sessions by HostState.sessions.collectAsState()
        val sharing by HostState.sharing.collectAsState()
        val snackbar = remember { SnackbarHostState() }

        LaunchedEffect(viewerMessage, notice) {
            val text = notice ?: viewerMessage ?: return@LaunchedEffect
            snackbar.showSnackbar(text)
            notice = null
            viewer.clearMessage()
        }

        Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            Column(modifier = Modifier.safeDrawingPadding()) {
                LiveBanner(sessions) { crossDesk.endAllHostSessions() }
                when (val current = state) {
                    is ViewerState.Live -> SessionScreen(current, viewer)
                    else -> Home(sharing, current)
                }
            }
            SnackbarHost(snackbar)
        }
        PendingConsentDialog(sharing)
    }

    @Composable
    private fun Home(
        sharing: Boolean,
        state: ViewerState,
    ) {
        val nearby by viewer.nearby.collectAsState()
        val saved by viewer.saved.collectAsState()
        HomeScreen(
            device = remember { crossDesk.device() },
            status = SharingStatus(sharing, remoteControlOn, unattended),
            nearby = nearby,
            saved = saved,
            busy = state != ViewerState.Idle,
            actions = homeActions(),
        )
        ConnectingDialog(state)
    }

    private fun homeActions() =
        HomeActions(
            onStartSharing = ::startSharing,
            onStopSharing = { ScreenShareService.stop(this) },
            onOpenAccessibility = { startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) },
            onSetPassword = ::saveUnattendedPassword,
            onClearPassword = {
                runCatching { crossDesk.clearUnattendedPassword() }
                unattended = crossDesk.hasUnattendedPassword()
            },
            onConnect = viewer::connect,
            onForget = viewer::forget,
        )

    /** Hashing the password with Argon2 takes a moment, so it runs off the main thread. */
    private fun saveUnattendedPassword(password: String) {
        lifecycleScope.launch {
            val result = withContext(Dispatchers.Default) { runCatching { crossDesk.setUnattendedPassword(password) } }
            notice = result.fold({ "Unattended password saved." }, { it.message ?: "Could not save the password." })
            unattended = crossDesk.hasUnattendedPassword()
        }
    }

    private fun startSharing() {
        val needsNotificationPermission =
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
        if (needsNotificationPermission) askForNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        val projection = getSystemService(MediaProjectionManager::class.java)
        askToShare.launch(projection.createScreenCaptureIntent())
    }

    @Composable
    private fun PendingConsentDialog(sharing: Boolean) {
        val broker = if (sharing) HostState.consent else null
        val pending = broker?.pending?.collectAsState()?.value ?: return
        ConsentDialog(pending) { decision -> broker.answer(pending, decision) }
    }

    @Composable
    private fun ConnectingDialog(state: ViewerState) {
        val text =
            when (state) {
                is ViewerState.Connecting -> "Connecting to ${state.address}…"
                is ViewerState.Awaiting -> "Waiting for the other person to allow it. Check that their screen shows code ${state.code}."
                else -> return
            }
        AlertDialog(
            onDismissRequest = { },
            title = { Text("Connecting") },
            text = { Text(text) },
            confirmButton = { TextButton(onClick = viewer::disconnect) { Text("Cancel") } },
        )
    }
}
