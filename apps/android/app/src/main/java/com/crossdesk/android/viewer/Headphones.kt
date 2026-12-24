package com.crossdesk.android.viewer

import android.media.AudioDeviceInfo

/**
 * The outputs that take the place of the phone's own loudspeaker: the types of [AudioDeviceInfo] for which Android
 * sends `ACTION_AUDIO_BECOMING_NOISY`.
 */
object Headphones {
    private val TYPES =
        setOf(
            AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
            AudioDeviceInfo.TYPE_WIRED_HEADSET,
            AudioDeviceInfo.TYPE_USB_HEADSET,
            AudioDeviceInfo.TYPE_USB_DEVICE,
            AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
            AudioDeviceInfo.TYPE_BLE_HEADSET,
            AudioDeviceInfo.TYPE_BLE_SPEAKER,
            AudioDeviceInfo.TYPE_BLE_BROADCAST,
            AudioDeviceInfo.TYPE_HEARING_AID,
            AudioDeviceInfo.TYPE_HDMI,
            AudioDeviceInfo.TYPE_LINE_ANALOG,
            AudioDeviceInfo.TYPE_DOCK_ANALOG,
        )

    /** From now on, the phone plays through its loudspeaker. */
    fun areGone(
        gone: List<Int>,
        left: List<Int>,
    ) = gone.any(TYPES::contains) && left.none(TYPES::contains)
}
