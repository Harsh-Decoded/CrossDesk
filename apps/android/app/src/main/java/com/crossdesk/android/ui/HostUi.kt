package com.crossdesk.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.crossdesk.android.host.PendingConsent
import uniffi.crossdesk_ffi.FfiConsentDecision
import uniffi.crossdesk_ffi.FfiHostSession
import uniffi.crossdesk_ffi.FfiPermissions

class HostSessionActions(
    val onManage: () -> Unit,
    val onEndAll: () -> Unit,
    val onPermissions: (FfiHostSession, FfiPermissions) -> Unit,
    val onEnd: (FfiHostSession) -> Unit,
)

private fun headline(sessions: List<FfiHostSession>): String {
    val first = sessions.first()
    if (sessions.size > 1) return "${sessions.size} devices are connected to this phone"
    val verb = if (first.permissions.controlInput) "controlling" else "viewing"
    return "${first.viewer.name} is $verb this phone"
}

/** The one amber alert shown whenever anyone is connected. Sessions are never hidden. */
@Composable
fun LiveBanner(
    sessions: List<FfiHostSession>,
    actions: HostSessionActions,
) {
    if (sessions.isEmpty()) return
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .background(CrossDeskColors.Live)
                .padding(horizontal = 16.dp, vertical = 8.dp)
                .semantics { liveRegion = LiveRegionMode.Assertive },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Text(headline(sessions), modifier = Modifier.weight(1f), fontWeight = FontWeight.SemiBold, color = CrossDeskColors.OnLive)
        TextButton(onClick = actions.onManage, colors = ButtonDefaults.textButtonColors(contentColor = CrossDeskColors.OnLive)) {
            Text("Manage")
        }
        Button(
            onClick = actions.onEndAll,
            colors = ButtonDefaults.buttonColors(containerColor = CrossDeskColors.OnLive, contentColor = CrossDeskColors.Live),
        ) { Text(if (sessions.size > 1) "End all" else "End session") }
    }
}

/** Everyone connected to this phone, with what each may do. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ConnectedDevicesSheet(
    sessions: List<FfiHostSession>,
    actions: HostSessionActions,
    onClose: () -> Unit,
) {
    if (sessions.isEmpty()) return
    ModalBottomSheet(onDismissRequest = onClose) {
        Column(
            modifier = Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 24.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text("Connected devices", style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            sessions.forEachIndexed { index, session ->
                if (index > 0) HorizontalDivider()
                ConnectedDevice(session, actions)
            }
        }
    }
}

@Composable
private fun ConnectedDevice(
    session: FfiHostSession,
    actions: HostSessionActions,
) {
    val permissions = session.permissions
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Column {
            Text(session.viewer.name, fontWeight = FontWeight.SemiBold)
            Hint("${session.viewer.deviceId}, from ${session.address}")
        }
        SwitchRow("Control this phone", permissions.controlInput, { actions.onPermissions(session, permissions.copy(controlInput = it)) })
        SwitchRow("Share the clipboard", permissions.clipboard, { actions.onPermissions(session, permissions.copy(clipboard = it)) })
        OutlinedButton(
            onClick = { actions.onEnd(session) },
            colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
        ) { Text("End session") }
    }
}

@Composable
fun ConsentDialog(
    pending: PendingConsent,
    onAnswer: (FfiConsentDecision) -> Unit,
) {
    val request = pending.request
    var allowControl by remember { mutableStateOf(request.requested.controlInput) }
    var allowClipboard by remember { mutableStateOf(request.requested.clipboard) }
    var trust by remember { mutableStateOf(false) }

    fun decision(allow: Boolean) =
        FfiConsentDecision(allow, request.requested.copy(controlInput = allowControl, clipboard = allowClipboard), allow && trust)

    AlertDialog(
        onDismissRequest = { onAnswer(decision(false)) },
        title = { Text("${request.viewer.name} wants to connect to this phone") },
        text = {
            Column(modifier = Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Hint("${platformName(request.viewer.platform)} device ${request.viewer.deviceId}, from ${request.address}")
                Text("The other person should see the same code:")
                Text(request.shortAuthCode, fontSize = 40.sp, fontWeight = FontWeight.Black)
                Hint("If the codes differ, decline. Someone may be listening in.")
                Text("Allow them to", fontWeight = FontWeight.SemiBold)
                CheckRow("Tap and type on this phone", allowControl) { allowControl = it }
                CheckRow("Share the clipboard", allowClipboard) { allowClipboard = it }
                CheckRow("Let this device connect later without asking", trust) { trust = it }
            }
        },
        confirmButton = { Button(onClick = { onAnswer(decision(true)) }) { Text("Allow") } },
        dismissButton = { TextButton(onClick = { onAnswer(decision(false)) }) { Text("Decline") } },
    )
}

@Composable
private fun CheckRow(
    label: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Checkbox(checked = checked, onCheckedChange = onChange)
        Text(label)
    }
}
