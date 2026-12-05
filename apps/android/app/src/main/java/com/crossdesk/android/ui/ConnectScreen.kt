package com.crossdesk.android.ui

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.sp
import uniffi.crossdesk_ffi.FfiAuthMethod
import uniffi.crossdesk_ffi.FfiNearbyDevice
import uniffi.crossdesk_ffi.FfiSavedHost

class ConnectActions(
    val onConnect: (String, FfiAuthMethod, String?) -> Unit,
    val onForget: (FfiSavedHost) -> Unit,
)

private val METHODS =
    listOf(FfiAuthMethod.ATTENDED to "Ask", FfiAuthMethod.PASSWORD to "Password", FfiAuthMethod.TRUSTED_DEVICE to "Trusted")

/** Control another device: by device ID, address, or from the lists below. */
@Composable
fun ConnectScreen(
    busy: Boolean,
    nearby: List<FfiNearbyDevice>,
    saved: List<FfiSavedHost>,
    actions: ConnectActions,
) {
    var target by rememberSaveable { mutableStateOf("") }
    var method by rememberSaveable { mutableStateOf(FfiAuthMethod.ATTENDED) }
    var password by rememberSaveable { mutableStateOf("") }

    Page {
        SectionCard("Control a remote device") {
            OutlinedTextField(
                value = target,
                onValueChange = { target = it },
                label = { Text("Device ID or address") },
                placeholder = { Text("K7QM-2XAD-4FTR") },
                singleLine = true,
                textStyle = TextStyle(fontSize = 20.sp, fontWeight = FontWeight.SemiBold),
                modifier = Modifier.fillMaxWidth(),
            )
            SegmentedChoice(METHODS, method) { method = it }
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
                onClick = { actions.onConnect(target.trim(), method, password.takeIf { method == FfiAuthMethod.PASSWORD }) },
                enabled = !busy && target.isNotBlank(),
                modifier = Modifier.fillMaxWidth(),
            ) { Text("Connect") }
        }
        SectionCard("On your network") {
            if (nearby.isEmpty()) Hint("No other CrossDesk devices found yet.")
            nearby.forEach { device ->
                val id = device.deviceId.orEmpty()
                DeviceRow(device.name, listOf(platformName(device.platform), id).filter { it.isNotEmpty() }.joinToString(" · "), {
                    target = id.ifEmpty { device.addresses.firstOrNull().orEmpty() }
                })
            }
        }
        SectionCard("Recent") {
            if (saved.isEmpty()) Hint("Devices you connect to appear here.")
            saved.forEach { host ->
                DeviceRow(
                    name = host.name,
                    detail = "${platformName(host.platform)} · ${host.deviceId}",
                    onClick = {
                        target = host.deviceId
                        method = FfiAuthMethod.TRUSTED_DEVICE
                    },
                    trailing = { TextButton(onClick = { actions.onForget(host) }) { Text("Forget") } },
                )
            }
        }
    }
}
