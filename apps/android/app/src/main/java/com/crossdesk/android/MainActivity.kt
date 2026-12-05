package com.crossdesk.android

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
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
import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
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
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.core.content.ContextCompat
import androidx.lifecycle.lifecycleScope
import com.crossdesk.android.core.NetworkAddresses
import com.crossdesk.android.host.HostState
import com.crossdesk.android.host.RemoteControlService
import com.crossdesk.android.host.ScreenShareService
import com.crossdesk.android.ui.ConnectActions
import com.crossdesk.android.ui.ConnectScreen
import com.crossdesk.android.ui.ConsentDialog
import com.crossdesk.android.ui.CrossDeskTheme
import com.crossdesk.android.ui.LiveBanner
import com.crossdesk.android.ui.SettingsActions
import com.crossdesk.android.ui.SettingsScreen
import com.crossdesk.android.ui.ShareActions
import com.crossdesk.android.ui.ShareScreen
import com.crossdesk.android.ui.SharingStatus
import com.crossdesk.android.ui.ThemeChoice
import com.crossdesk.android.ui.session.SessionScreen
import com.crossdesk.android.viewer.InputMode
import com.crossdesk.android.viewer.ViewerState
import com.crossdesk.android.viewer.ViewerViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.crossdesk_ffi.FfiHostSession
import uniffi.crossdesk_ffi.FfiTrustedDevice

private enum class Tab(
    val label: String,
    @param:DrawableRes val icon: Int,
) {
    CONNECT("Connect", R.drawable.ic_connect),
    SHARE("Share", R.drawable.ic_share),
    SETTINGS("Settings", R.drawable.ic_settings),
}

class MainActivity : ComponentActivity() {
    private val viewer: ViewerViewModel by viewModels()
    private val preferences by lazy { appPreferences }
    private var remoteControlOn by mutableStateOf(false)
    private var unattended by mutableStateOf(false)
    private var notice by mutableStateOf<String?>(null)
    private var theme by mutableStateOf(ThemeChoice.SYSTEM)
    private var inputMode by mutableStateOf(InputMode.MOUSE)
    private var trusted by mutableStateOf(emptyList<FfiTrustedDevice>())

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
        theme = preferences.theme
        inputMode = preferences.inputMode
        setContent { CrossDeskTheme(theme) { App() } }
    }

    override fun onResume() {
        super.onResume()
        remoteControlOn = RemoteControlService.instance != null
        unattended = crossDesk.hasUnattendedPassword()
        trusted = crossDesk.trustedDevices()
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
            when (val current = state) {
                is ViewerState.Live ->
                    Column {
                        LiveBanner(sessions) { crossDesk.endAllHostSessions() }
                        SessionScreen(current, viewer, preferences)
                    }
                else -> Tabs(sharing, sessions, current, snackbar)
            }
        }
        PendingConsentDialog(sharing)
    }

    @Composable
    private fun Tabs(
        sharing: Boolean,
        sessions: List<FfiHostSession>,
        state: ViewerState,
        snackbar: SnackbarHostState,
    ) {
        var tab by rememberSaveable { mutableStateOf(Tab.CONNECT) }
        Scaffold(
            modifier = Modifier.safeDrawingPadding(),
            topBar = { LiveBanner(sessions) { crossDesk.endAllHostSessions() } },
            bottomBar = {
                NavigationBar {
                    Tab.entries.forEach { entry ->
                        NavigationBarItem(
                            selected = tab == entry,
                            onClick = { tab = entry },
                            icon = { Icon(painterResource(entry.icon), contentDescription = null) },
                            label = { Text(entry.label) },
                        )
                    }
                }
            },
            snackbarHost = { SnackbarHost(snackbar) },
        ) { padding ->
            Box(modifier = Modifier.padding(padding)) {
                when (tab) {
                    Tab.CONNECT -> Connect(state)
                    Tab.SHARE -> Share(sharing)
                    Tab.SETTINGS -> Settings()
                }
            }
        }
        ConnectingDialog(state)
    }

    @Composable
    private fun Connect(state: ViewerState) {
        val nearby by viewer.nearby.collectAsState()
        val saved by viewer.saved.collectAsState()
        ConnectScreen(
            busy = state != ViewerState.Idle,
            nearby = nearby,
            saved = saved,
            actions = ConnectActions(onConnect = viewer::connect, onForget = viewer::forget),
        )
    }

    @Composable
    private fun Share(sharing: Boolean) {
        ShareScreen(
            device = remember { crossDesk.device() },
            addresses = remember(sharing) { NetworkAddresses.current(this) },
            status = SharingStatus(sharing, remoteControlOn, unattended),
            actions =
                ShareActions(
                    onStartSharing = ::startSharing,
                    onStopSharing = { ScreenShareService.stop(this) },
                    onOpenAccessibility = { startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) },
                    onSetPassword = ::saveUnattendedPassword,
                    onClearPassword = {
                        runCatching { crossDesk.clearUnattendedPassword() }
                        unattended = crossDesk.hasUnattendedPassword()
                    },
                    onCopyId = ::copyDeviceId,
                ),
        )
    }

    @Composable
    private fun Settings() {
        SettingsScreen(
            theme = theme,
            inputMode = inputMode,
            trusted = trusted,
            version = appVersion(),
            actions =
                SettingsActions(
                    onTheme = { choice ->
                        theme = choice
                        preferences.theme = choice
                    },
                    onInputMode = { mode ->
                        inputMode = mode
                        preferences.inputMode = mode
                    },
                    onRevoke = { entry ->
                        runCatching { crossDesk.revokeDevice(entry.device.fingerprint) }
                        trusted = crossDesk.trustedDevices()
                    },
                ),
        )
    }

    private fun appVersion(): String = packageManager.getPackageInfo(packageName, 0).versionName.orEmpty()

    private fun copyDeviceId() {
        val clipboard = getSystemService(ClipboardManager::class.java)
        clipboard.setPrimaryClip(ClipData.newPlainText("CrossDesk device ID", crossDesk.device().deviceId))
        notice = "Device ID copied."
    }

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
