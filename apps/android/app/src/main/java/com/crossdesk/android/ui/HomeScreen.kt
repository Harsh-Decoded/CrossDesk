package com.crossdesk.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.crossdesk.android.R
import uniffi.crossdesk_ffi.FfiDevice
import uniffi.crossdesk_ffi.FfiSavedHost

/** What other people need to reach this phone, and whether they may. */
data class ThisDevice(
    val device: FfiDevice,
    val addresses: List<String>,
    val port: Int,
    val sharing: Boolean,
    val remoteControlOn: Boolean,
    val unattended: Boolean,
)

class HomeActions(
    val onSharingChange: (Boolean) -> Unit,
    val onOpenAccessibility: () -> Unit,
    val onUnattendedChange: (Boolean) -> Unit,
    val onChangePassword: () -> Unit,
    val onCopyId: () -> Unit,
    val onConnect: (address: String, password: String) -> Unit,
)

/** Same layout as the desktop home page: this device, connect to another, recent devices. */
@Composable
fun HomeScreen(
    thisDevice: ThisDevice,
    recent: List<FfiSavedHost>,
    busy: Boolean,
    actions: HomeActions,
) {
    Page {
        ThisDeviceCard(thisDevice, actions)
        ConnectCard(busy, actions.onConnect)
        RecentCard(recent, busy, actions.onConnect)
    }
}

@Composable
private fun ThisDeviceCard(
    state: ThisDevice,
    actions: HomeActions,
) {
    SectionCard("Allow remote control") {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(modifier = Modifier.weight(1f)) {
                Hint("Your ID")
                DeviceIdText(state.device.deviceId)
            }
            IconButton(onClick = actions.onCopyId) {
                Icon(painterResource(R.drawable.ic_copy), contentDescription = "Copy device ID")
            }
        }
        Column {
            Text("${state.device.name}, ${platformName(state.device.platform)}", fontWeight = FontWeight.SemiBold)
            Hint(reachText(state.addresses, state.port))
        }
        HorizontalDivider()
        SwitchRow(
            label = "Let others connect",
            hint = if (state.sharing) "Devices on your network can ask to see this screen." else "Nobody can connect to this phone.",
            checked = state.sharing,
            onChange = actions.onSharingChange,
        )
        if (!state.remoteControlOn) {
            Column {
                Hint("To let others tap and type, turn on CrossDesk in Accessibility settings.")
                TextButton(onClick = actions.onOpenAccessibility) { Text("Open Accessibility settings") }
            }
        }
        SwitchRow(
            label = "Unattended access",
            hint =
                if (state.unattended) {
                    "Devices that know the password connect without approval."
                } else {
                    "Someone at this phone approves each connection."
                },
            checked = state.unattended,
            onChange = actions.onUnattendedChange,
        )
        if (state.unattended) {
            TextButton(onClick = actions.onChangePassword) { Text("Change password") }
        }
    }
}

private fun reachText(
    addresses: List<String>,
    port: Int,
): String =
    if (addresses.isEmpty()) {
        "No network connection."
    } else {
        "Reach it at " + addresses.joinToString(", ") { "$it:$port" }
    }

@Composable
private fun ConnectCard(
    busy: Boolean,
    onConnect: (String, String) -> Unit,
) {
    var address by rememberSaveable { mutableStateOf("") }
    var password by rememberSaveable { mutableStateOf("") }
    val canConnect = !busy && address.isNotBlank()
    val connect = {
        onConnect(address.trim(), password)
        password = ""
    }
    SectionCard("Control a remote device") {
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = address,
                onValueChange = { address = it },
                label = { Text("Device ID or address") },
                placeholder = { Text("K7QM-2XAD-4FTR") },
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Next),
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = password,
                onValueChange = { password = it },
                label = { Text("Password (optional)") },
                visualTransformation = PasswordVisualTransformation(),
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = ImeAction.Go),
                keyboardActions = KeyboardActions(onGo = { if (canConnect) connect() }),
                modifier = Modifier.fillMaxWidth(),
            )
            Hint("Without a password, the other person is asked to allow it. Devices they trust connect at once.")
        }
        Button(onClick = connect, enabled = canConnect, modifier = Modifier.fillMaxWidth()) {
            Text("Connect")
        }
    }
}

@Composable
private fun RecentCard(
    recent: List<FfiSavedHost>,
    busy: Boolean,
    onConnect: (String, String) -> Unit,
) {
    SectionCard("Recent") {
        if (recent.isEmpty()) Hint("Devices you connect to appear here.")
        recent.take(RECENT_SHOWN).forEach { host ->
            DeviceRow(host.name, "${platformName(host.platform)} · ${timeAgo(host.lastConnectedUnix)}") {
                OutlinedButton(onClick = { onConnect(host.address, "") }, enabled = !busy) { Text("Connect") }
            }
        }
    }
}

private const val RECENT_SHOWN = 5
