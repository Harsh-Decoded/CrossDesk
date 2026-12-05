package com.crossdesk.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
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

/** Amber strip shown whenever someone is connected to this phone. */
@Composable
fun LiveBanner(
    sessions: List<FfiHostSession>,
    onEndAll: () -> Unit,
) {
    val first = sessions.firstOrNull() ?: return
    val text =
        if (sessions.size > 1) {
            "${sessions.size} people are connected to this phone"
        } else {
            "${first.viewer.name} can see your screen"
        }
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .background(CrossDeskColors.Live)
                .padding(16.dp)
                .semantics { liveRegion = LiveRegionMode.Assertive },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(text, modifier = Modifier.weight(1f), fontWeight = FontWeight.SemiBold, color = CrossDeskColors.OnLive)
        Button(
            onClick = onEndAll,
            colors = ButtonDefaults.buttonColors(containerColor = CrossDeskColors.OnLive, contentColor = CrossDeskColors.Live),
        ) { Text(if (sessions.size > 1) "End all" else "End session") }
    }
}

@Composable
fun ConsentDialog(
    pending: PendingConsent,
    onAnswer: (FfiConsentDecision) -> Unit,
) {
    val request = pending.request
    var allowControl by remember { mutableStateOf(request.requested.controlInput) }
    var trust by remember { mutableStateOf(false) }

    fun decision(allow: Boolean) = FfiConsentDecision(allow, request.requested.copy(controlInput = allowControl), allow && trust)

    AlertDialog(
        onDismissRequest = { onAnswer(decision(false)) },
        title = { Text("${request.viewer.name} wants to connect") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                Text("Device ${request.viewer.deviceId}, from ${request.address}")
                Text("The other person should see the same code:")
                Text(request.shortAuthCode, fontSize = 40.sp, fontWeight = FontWeight.Black)
                Hint("If the codes differ, decline.")
                CheckRow("Let them tap and type", allowControl) { allowControl = it }
                CheckRow("Let this device connect later without asking", trust) { trust = it }
            }
        },
        confirmButton = { Button(onClick = { onAnswer(decision(true)) }) { Text("Allow") } },
        dismissButton = { TextButton(onClick = { onAnswer(decision(false)) }) { Text("Decline") } },
    )
}

@Composable
fun CheckRow(
    label: String,
    checked: Boolean,
    onChange: (Boolean) -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        Checkbox(checked = checked, onCheckedChange = onChange)
        Text(label)
    }
}
