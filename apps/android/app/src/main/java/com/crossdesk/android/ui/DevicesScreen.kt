package com.crossdesk.android.ui

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import uniffi.crossdesk_ffi.FfiNearbyDevice
import uniffi.crossdesk_ffi.FfiSavedHost
import uniffi.crossdesk_ffi.FfiTrustedDevice

data class DeviceLists(
    val nearby: List<FfiNearbyDevice>,
    val remembered: List<FfiSavedHost>,
    val trusted: List<FfiTrustedDevice>,
)

class DevicesActions(
    val onConnect: (address: String) -> Unit,
    val onForget: (FfiSavedHost) -> Unit,
    val onRevoke: (FfiTrustedDevice) -> Unit,
)

/** Devices on the network, devices connected to before, and devices this phone trusts. */
@Composable
fun DevicesScreen(
    lists: DeviceLists,
    busy: Boolean,
    actions: DevicesActions,
) {
    var revoking by remember { mutableStateOf<FfiTrustedDevice?>(null) }
    Page(title = "Devices") {
        SectionCard("On your network") {
            if (lists.nearby.isEmpty()) Hint("No other CrossDesk devices found on this network yet.")
            lists.nearby.forEach { device ->
                val target = device.deviceId ?: device.addresses.firstOrNull().orEmpty()
                DeviceRow(device.name, listOf(platformName(device.platform), device.deviceId.orEmpty()).joinToString(" · ")) {
                    OutlinedButton(onClick = { actions.onConnect(target) }, enabled = !busy) { Text("Connect") }
                }
            }
        }
        SectionCard("Remembered") {
            Hint("Devices this phone connected to. CrossDesk warns you if one of them changes identity.")
            if (lists.remembered.isEmpty()) Hint("Devices you connect to appear here.")
            lists.remembered.forEach { host ->
                DeviceRow(host.name, "${host.deviceId} · ${timeAgo(host.lastConnectedUnix)}") {
                    TextButton(onClick = { actions.onForget(host) }) { Text("Forget") }
                    OutlinedButton(onClick = { actions.onConnect(host.address) }, enabled = !busy) { Text("Connect") }
                }
            }
        }
        SectionCard("Trusted by this phone") {
            Hint("These devices connect without anyone approving. A device is added when you tick \"connect later without asking\".")
            if (lists.trusted.isEmpty()) Hint("No trusted devices. Every connection needs your approval or the password.")
            lists.trusted.forEach { entry ->
                DeviceRow(entry.device.name, "${platformName(entry.device.platform)} · ${entry.device.deviceId}") {
                    TextButton(onClick = { revoking = entry }) { Text("Remove access") }
                }
            }
        }
    }
    revoking?.let { entry ->
        AlertDialog(
            onDismissRequest = { revoking = null },
            title = { Text("Remove access for ${entry.device.name}?") },
            text = { Text("It will be disconnected now and must ask again next time.") },
            confirmButton = {
                TextButton(onClick = {
                    revoking = null
                    actions.onRevoke(entry)
                }) { Text("Remove access") }
            },
            dismissButton = { TextButton(onClick = { revoking = null }) { Text("Cancel") } },
        )
    }
}
