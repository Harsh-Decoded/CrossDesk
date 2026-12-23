package com.crossdesk.android.ui.device

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.crossdesk.android.look.Lamp
import com.crossdesk.android.ui.parts.AboutLine
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.CopyButton
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.Page
import com.crossdesk.android.ui.parts.RowValue
import com.crossdesk.android.ui.parts.RowWords
import com.crossdesk.android.ui.parts.Rows
import uniffi.crossdesk_ffi.Device

/** One other device: connect to it, or forget it. */
@Composable
fun DevicePage(
    device: Device,
    onBack: () -> Unit,
    onConnect: () -> Unit,
    onForget: () -> Unit,
) {
    Page(device.name, onBack) {
        AboutLine(device.platform, if (device.near) Lamp.LIT else Lamp.DARK, device.about)
        AppButton("Connect", onConnect, Modifier.fillMaxWidth(), ButtonKind.MAIN)
        Rows {
            // A device that did not tell its ID is known by its address alone.
            if (device.id != device.address) Fact("ID", device.id)
            Fact("Address", device.address)
            ListRow {
                RowWords("You last connected")
                RowValue(device.last)
            }
        }
        if (device.saved) AppButton("Forget this device…", onForget, Modifier.fillMaxWidth(), ButtonKind.DANGER)
    }
}

@Composable
private fun Fact(
    name: String,
    text: String,
) {
    ListRow(end = { CopyButton(text) }) { RowWords(name, text) }
}
