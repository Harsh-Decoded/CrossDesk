package com.crossdesk.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import uniffi.crossdesk_ffi.FfiAuthMethod
import uniffi.crossdesk_ffi.FfiDevice
import uniffi.crossdesk_ffi.FfiNearbyDevice
import uniffi.crossdesk_ffi.FfiSavedHost

data class SharingStatus(
    val sharing: Boolean,
    val remoteControlOn: Boolean,
    val unattended: Boolean,
)

class HomeActions(
    val onStartSharing: () -> Unit,
    val onStopSharing: () -> Unit,
    val onOpenAccessibility: () -> Unit,
    val onSetPassword: (String) -> Unit,
    val onClearPassword: () -> Unit,
    val onConnect: (String, FfiAuthMethod, String?) -> Unit,
    val onForget: (FfiSavedHost) -> Unit,
)

@Composable
fun HomeScreen(
    device: FfiDevice,
    status: SharingStatus,
    nearby: List<FfiNearbyDevice>,
    saved: List<FfiSavedHost>,
    busy: Boolean,
    actions: HomeActions,
) {
    Column(
        modifier = Modifier.verticalScroll(rememberScrollState()).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Panel {
            Text("This phone", fontWeight = FontWeight.Bold)
            Text(
                device.deviceId,
                fontSize = 40.sp,
                fontWeight = FontWeight.Black,
                letterSpacing = (-1).sp,
                modifier = Modifier.semantics { contentDescription = "Device ID ${device.deviceId.replace('-', ' ')}" },
            )
            Text(device.name, color = CrossDeskColors.InkSoft)
            HorizontalDivider()
            SharingSection(status, actions)
        }
        ConnectPanel(busy, nearby, saved, actions)
    }
}

@Composable
private fun SharingSection(
    status: SharingStatus,
    actions: HomeActions,
) {
    var password by rememberSaveable { mutableStateOf("") }
    if (status.sharing) {
        Text("Sharing is on. Devices on your network can ask to see this screen.")
        OutlinedButton(onClick = actions.onStopSharing) { Text("Stop sharing") }
    } else {
        Text("Let a computer on your network see this screen.")
        Button(onClick = actions.onStartSharing) { Text("Share this phone") }
    }
    if (!status.remoteControlOn) {
        Text("To let others tap and type, turn on CrossDesk in Accessibility settings.", color = CrossDeskColors.InkSoft)
        TextButton(onClick = actions.onOpenAccessibility) { Text("Open Accessibility settings") }
    }
    if (status.unattended) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Unattended access is on.", color = CrossDeskColors.InkSoft, modifier = Modifier.weight(1f))
            TextButton(onClick = actions.onClearPassword) { Text("Turn off") }
        }
    } else {
        Text("Unattended access is off. You approve each connection.", color = CrossDeskColors.InkSoft)
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedTextField(
            value = password,
            onValueChange = { password = it },
            label = { Text("New unattended password") },
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
            modifier = Modifier.weight(1f),
            singleLine = true,
        )
        OutlinedButton(onClick = {
            actions.onSetPassword(password)
            password = ""
        }, enabled = password.length >= MIN_PASSWORD) { Text("Save") }
    }
}

@Composable
private fun ConnectPanel(
    busy: Boolean,
    nearby: List<FfiNearbyDevice>,
    saved: List<FfiSavedHost>,
    actions: HomeActions,
) {
    var address by rememberSaveable { mutableStateOf("") }
    var method by rememberSaveable { mutableStateOf(FfiAuthMethod.ATTENDED) }
    var password by rememberSaveable { mutableStateOf("") }
    val methods = listOf(FfiAuthMethod.ATTENDED to "Ask", FfiAuthMethod.PASSWORD to "Password", FfiAuthMethod.TRUSTED_DEVICE to "Trusted")

    Panel {
        Text("Connect to another device", fontWeight = FontWeight.Bold)
        OutlinedTextField(
            value = address,
            onValueChange = { address = it },
            label = { Text("Address") },
            placeholder = { Text("192.168.1.31") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
            methods.forEachIndexed { index, (value, label) ->
                SegmentedButton(
                    selected = method == value,
                    onClick = { method = value },
                    shape = SegmentedButtonDefaults.itemShape(index, methods.size),
                ) { Text(label) }
            }
        }
        if (method == FfiAuthMethod.PASSWORD) {
            OutlinedTextField(
                value = password,
                onValueChange = { password = it },
                label = { Text("Password of the other device") },
                visualTransformation = PasswordVisualTransformation(),
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
        }
        Button(
            onClick = { actions.onConnect(address.trim(), method, password.takeIf { method == FfiAuthMethod.PASSWORD }) },
            enabled = !busy && address.isNotBlank(),
        ) { Text("Connect") }

        Text("On your network", fontWeight = FontWeight.Bold)
        if (nearby.isEmpty()) Text("No other CrossDesk devices found yet.", color = CrossDeskColors.InkSoft)
        nearby.forEach { device ->
            DeviceRow(device.name, device.deviceId.orEmpty()) { address = device.addresses.firstOrNull().orEmpty() }
        }

        Text("Recent", fontWeight = FontWeight.Bold)
        if (saved.isEmpty()) Text("Devices you connect to appear here.", color = CrossDeskColors.InkSoft)
        saved.forEach { host ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(modifier = Modifier.weight(1f)) {
                    DeviceRow(host.name, host.address) {
                        address = host.address
                        method = FfiAuthMethod.TRUSTED_DEVICE
                    }
                }
                TextButton(onClick = { actions.onForget(host) }) { Text("Forget") }
            }
        }
    }
}

@Composable
private fun DeviceRow(
    name: String,
    detail: String,
    onClick: () -> Unit,
) {
    Column(modifier = Modifier.fillMaxWidth().clickable(onClick = onClick).padding(vertical = 8.dp)) {
        Text(name, fontWeight = FontWeight.SemiBold)
        Text(detail, color = CrossDeskColors.InkSoft)
    }
}

@Composable
private fun Panel(content: @Composable () -> Unit) {
    Column(
        modifier = Modifier.fillMaxWidth().background(CrossDeskColors.Panel).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) { content() }
}

private const val MIN_PASSWORD = 8
