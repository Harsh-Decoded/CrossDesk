package com.crossdesk.android.ui.home

import uniffi.crossdesk_ffi.Device

/** The one field to reach a device: what is typed there, and which devices the list shows then. */
data class DeviceSearch(
    val text: String = "",
    /** Several devices have the name that was typed: one of them has to be chosen. */
    val sameName: List<String> = emptyList(),
    /** Why typing this did not connect. */
    val problem: String? = null,
) {
    val isTyped get() = text.isNotBlank()

    fun shows(device: Device): Boolean = if (sameName.isEmpty()) device.search.contains(text.trim().lowercase()) else device.id in sameName
}
