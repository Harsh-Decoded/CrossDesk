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
import com.crossdesk.android.core.NetworkAddresses
import com.crossdesk.android.host.HostState
import com.crossdesk.android.host.HostViewModel
import com.crossdesk.android.host.RemoteControlService
import com.crossdesk.android.host.ScreenShareService
import com.crossdesk.android.ui.ActivityScreen
import com.crossdesk.android.ui.ConnectedDevicesSheet
import com.crossdesk.android.ui.ConsentDialog
import com.crossdesk.android.ui.CrossDeskTheme
import com.crossdesk.android.ui.DeviceLists
import com.crossdesk.android.ui.DevicesActions
import com.crossdesk.android.ui.DevicesScreen
import com.crossdesk.android.ui.HomeActions
import com.crossdesk.android.ui.HomeScreen
import com.crossdesk.android.ui.HostSessionActions
import com.crossdesk.android.ui.LiveBanner
import com.crossdesk.android.ui.PasswordDialog
import com.crossdesk.android.ui.SettingsActions
import com.crossdesk.android.ui.SettingsScreen
import com.crossdesk.android.ui.SettingsState
import com.crossdesk.android.ui.ThemeChoice
import com.crossdesk.android.ui.ThisDevice
import com.crossdesk.android.ui.session.SessionScreen
import com.crossdesk.android.viewer.InputMode
import com.crossdesk.android.viewer.ViewerState
import com.crossdesk.android.viewer.ViewerViewModel

private enum class Tab(
    val label: String,
    @param:DrawableRes val icon: Int,
) {
    HOME("Home", R.drawable.ic_home),
    DEVICES("Devices", R.drawable.ic_devices),
    ACTIVITY("Activity", R.drawable.ic_activity),
    SETTINGS("Settings", R.drawable.ic_settings),
}

class MainActivity : ComponentActivity() {
    private val viewer: ViewerViewModel by viewModels()
    private val host: HostViewModel by viewModels()
    private val preferences by lazy { appPreferences }
    private var remoteControlOn by mutableStateOf(false)
    private var notice by mutableStateOf<String?>(null)
    private var theme by mutableStateOf(ThemeChoice.SYSTEM)
    private var inputMode by mutableStateOf(InputMode.MOUSE)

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
        host.refresh()
    }

    @Composable
    private fun App() {
        val state by viewer.state.collectAsState()
        val sessions by HostState.sessions.collectAsState()
        val sharing by HostState.sharing.collectAsState()
        var managing by rememberSaveable { mutableStateOf(false) }
        val nobodyConnected = sessions.isEmpty()
        // Otherwise the list would pop up again by itself when the next person connects.
        LaunchedEffect(nobodyConnected) { if (nobodyConnected) managing = false }
        val snackbar = remember { SnackbarHostState() }
        Messages(snackbar)

        val sessionActions =
            HostSessionActions(
                onManage = { managing = true },
                onEndAll = host::endAllSessions,
                onPermissions = host::setPermissions,
                onEnd = host::endSession,
            )
        val banner = @Composable { LiveBanner(sessions, sessionActions) }
        Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            when (val current = state) {
                is ViewerState.Live -> SessionScreen(current, viewer, preferences, topBar = banner)
                else -> Tabs(current, sharing, banner, snackbar)
            }
        }
        if (managing) ConnectedDevicesSheet(sessions, sessionActions) { managing = false }
        PendingConsentDialog(sharing)
    }

    /** One snackbar for messages from this screen, the viewer and the host. */
    @Composable
    private fun Messages(snackbar: SnackbarHostState) {
        val viewerMessage by viewer.message.collectAsState()
        val hostMessage by host.message.collectAsState()
        LaunchedEffect(viewerMessage, hostMessage, notice) {
            val text = notice ?: viewerMessage ?: hostMessage ?: return@LaunchedEffect
            // Cleared only after it was shown: clearing first would restart this effect and cancel the snackbar.
            snackbar.showSnackbar(text)
            notice = null
            viewer.clearMessage()
            host.clearMessage()
        }
    }

    @Composable
    private fun Tabs(
        state: ViewerState,
        sharing: Boolean,
        banner: @Composable () -> Unit,
        snackbar: SnackbarHostState,
    ) {
        var tab by rememberSaveable { mutableStateOf(Tab.HOME) }
        Scaffold(
            modifier = Modifier.safeDrawingPadding(),
            topBar = banner,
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
                val busy = state != ViewerState.Idle
                when (tab) {
                    Tab.HOME -> HomeTab(sharing, busy)
                    Tab.DEVICES -> DevicesTab(busy)
                    Tab.ACTIVITY -> ActivityTab()
                    Tab.SETTINGS -> SettingsTab()
                }
            }
        }
        ConnectingDialog(state)
    }

    @Composable
    private fun HomeTab(
        sharing: Boolean,
        busy: Boolean,
    ) {
        val saved by viewer.saved.collectAsState()
        val unattended by host.unattended.collectAsState()
        val config by host.config.collectAsState()
        var settingPassword by rememberSaveable { mutableStateOf(false) }
        val thisDevice =
            ThisDevice(
                device = remember { crossDesk.device() },
                addresses = remember(sharing) { NetworkAddresses.current(this) },
                port = config.port.toInt(),
                sharing = sharing,
                remoteControlOn = remoteControlOn,
                unattended = unattended,
            )
        HomeScreen(
            thisDevice = thisDevice,
            recent = saved,
            busy = busy,
            actions =
                HomeActions(
                    onSharingChange = { on -> if (on) startSharing() else ScreenShareService.stop(this) },
                    onOpenAccessibility = { startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) },
                    onUnattendedChange = { on -> if (on) settingPassword = true else host.turnOffUnattended() },
                    onChangePassword = { settingPassword = true },
                    onCopyId = ::copyDeviceId,
                    onConnect = viewer::connect,
                ),
        )
        if (settingPassword) {
            PasswordDialog(
                onSave = { password ->
                    settingPassword = false
                    host.setUnattendedPassword(password)
                },
                onCancel = { settingPassword = false },
            )
        }
    }

    @Composable
    private fun DevicesTab(busy: Boolean) {
        val nearby by viewer.nearby.collectAsState()
        val saved by viewer.saved.collectAsState()
        val trusted by host.trusted.collectAsState()
        LaunchedEffect(Unit) { host.refresh() }
        DevicesScreen(
            lists = DeviceLists(nearby, saved, trusted),
            busy = busy,
            actions =
                DevicesActions(
                    onConnect = { address -> viewer.connect(address) },
                    onForget = viewer::forget,
                    onRevoke = host::revoke,
                ),
        )
    }

    @Composable
    private fun ActivityTab() {
        val records by host.activity.collectAsState()
        LaunchedEffect(Unit) { host.refresh() }
        ActivityScreen(records)
    }

    @Composable
    private fun SettingsTab() {
        val config by host.config.collectAsState()
        SettingsScreen(
            state =
                SettingsState(
                    deviceName = remember { crossDesk.device().name },
                    host = config,
                    theme = theme,
                    inputMode = inputMode,
                    version = appVersion(),
                ),
            actions =
                SettingsActions(
                    onHostConfig = host::saveConfig,
                    onTheme = { choice ->
                        theme = choice
                        preferences.theme = choice
                    },
                    onInputMode = { mode ->
                        inputMode = mode
                        preferences.inputMode = mode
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
