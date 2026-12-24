package com.crossdesk.android.viewer

import android.media.AudioDeviceInfo

/** What one person heard in headphones must not come out of the loudspeaker. */
class Headphones {
    private var wereThere = false

    /**
     * True if they were there before and are gone now, so the sound has to go off. It says so once: whoever then
     * switches the sound on again wants to hear the loudspeaker.
     */
    @Synchronized
    fun areGone(areThere: Boolean): Boolean {
        val areGone = wereThere && !areThere
        wereThere = areThere
        return areGone
    }

    /** The person starts a session or switches the sound on, and wants to hear it wherever it comes out now. */
    @Synchronized
    fun forget() {
        wereThere = false
    }

    companion object {
        /**
         * The outputs that take the place of the phone's own loudspeaker: the types of [AudioDeviceInfo] for which
         * Android sends `ACTION_AUDIO_BECOMING_NOISY`.
         */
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

        fun areAmong(outputs: List<Int>) = outputs.any(TYPES::contains)
    }
}
