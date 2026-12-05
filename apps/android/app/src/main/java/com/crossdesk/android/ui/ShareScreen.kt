package com.crossdesk.android.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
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
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.crossdesk.android.R
import uniffi.crossdesk_ffi.FfiDevice

data class SharingStatus(
    val sharing: Boolean,
    val remoteControlOn: Boolean,
    val unattended: Boolean,
)

class ShareActions(
    val onStartSharing: () -> Unit,
    val onStopSharing: () -> Unit,
    val onOpenAccessibility: () -> Unit,
    val onSetPassword: (String) -> Unit,
    val onClearPassword: () -> Unit,
    val onCopyId: () -> Unit,
)

/** Let another device see and control this phone. */
@Composable
fun ShareScreen(
    device: FfiDevice,
    addresses: List<String>,
    status: SharingStatus,
    actions: ShareActions,
) {
    Page {
        SectionCard("Allow remote control") {
            Hint("Your ID")
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    device.deviceId,
                    fontSize = 34.sp,
                    fontWeight = FontWeight.Black,
                    modifier =
                        Modifier.weight(1f).semantics {
                            contentDescription = "Device ID ${device.deviceId.replace('-', ' ')}"
                        },
                )
                IconButton(onClick = actions.onCopyId) {
                    Icon(painterResource(R.drawable.ic_copy), contentDescription = "Copy device ID")
                }
            }
            Hint(
                if (addresses.isEmpty()) {
                    "${device.name} · no network"
                } else {
                    "${device.name} · ${addresses.joinToString(", ")}"
                },
            )
            HorizontalDivider()
            if (status.sharing) {
                Text("Sharing is on. Devices on your network can ask to see this screen.")
                OutlinedButton(onClick = actions.onStopSharing, modifier = Modifier.fillMaxWidth()) { Text("Stop sharing") }
            } else {
                Text("Let a computer on your network see this screen.")
                Button(onClick = actions.onStartSharing, modifier = Modifier.fillMaxWidth()) { Text("Share this phone") }
            }
        }
        SectionCard("Remote control") {
            if (status.remoteControlOn) {
                Hint("On. People you allow can tap and type on this phone.")
            } else {
                Hint("To let others tap and type, turn on CrossDesk in Accessibility settings.")
                TextButton(onClick = actions.onOpenAccessibility) { Text("Open Accessibility settings") }
            }
        }
        UnattendedCard(status.unattended, actions)
    }
}

@Composable
private fun UnattendedCard(
    enabled: Boolean,
    actions: ShareActions,
) {
    var password by rememberSaveable { mutableStateOf("") }
    SectionCard("Unattended access") {
        if (enabled) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Hint("On. Devices that know the password connect without asking.")
                TextButton(onClick = actions.onClearPassword) { Text("Turn off") }
            }
        } else {
            Hint("Off. You approve each connection.")
        }
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = password,
                onValueChange = { password = it },
                label = { Text(if (enabled) "New password" else "Password") },
                visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedButton(
                onClick = {
                    actions.onSetPassword(password)
                    password = ""
                },
                enabled = password.length >= MIN_PASSWORD,
            ) { Text("Save password") }
        }
    }
}

private const val MIN_PASSWORD = 8
