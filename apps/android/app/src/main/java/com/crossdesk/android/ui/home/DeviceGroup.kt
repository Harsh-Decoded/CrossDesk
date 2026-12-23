package com.crossdesk.android.ui.home

import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.DevicePicture
import com.crossdesk.android.look.Lamp
import com.crossdesk.android.ui.parts.Hint
import com.crossdesk.android.ui.parts.ListCard
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.RowWords
import com.crossdesk.android.ui.parts.Section
import uniffi.crossdesk_ffi.Device

/** Devices under one title, or nothing at all. */
@Composable
fun DeviceGroup(
    title: String,
    devices: List<Device>,
    onOpen: (Device) -> Unit,
) {
    if (devices.isEmpty()) return
    Section(title) {
        ListCard {
            devices.forEach { device ->
                ListRow(height = 60.dp, onClick = { onOpen(device) }) {
                    DevicePicture(device.platform, if (device.near) Lamp.LIT else Lamp.DARK, 36.dp)
                    RowWords(device.name, device.system)
                    Hint(device.`when`)
                }
            }
        }
    }
}
