package com.crossdesk.android.viewer

import android.media.AudioDeviceInfo

/** The outputs that take the place of the phone's own loudspeaker. The types are those of [AudioDeviceInfo]. */
object Headphones {
    private val TYPES =
        setOf(
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
            AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_USB_HEADSET,
            AudioDeviceInfo.TYPE_USB_DEVICE,
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
            AudioDeviceInfo.TYPE_BLE_HEADSET,
            AudioDeviceInfo.TYPE_HEARING_AID,
        )

    /** From now on, the phone plays through its loudspeaker. */
    fun areGone(
        gone: List<Int>,
        left: List<Int>,
    ) = gone.any(TYPES::contains) && left.none(TYPES::contains)
}
