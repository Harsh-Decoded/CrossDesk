package com.crossdesk.android.viewer

import uniffi.crossdesk_ffi.FfiNearbyDevice
import uniffi.crossdesk_ffi.FfiSavedHost

/** Lets people connect by device ID as well as by address. */
object DeviceTarget {
    /** A device ID of a known device becomes its address. Anything else is returned as typed. */
    fun resolve(
        typed: String,
        nearby: List<FfiNearbyDevice>,
        saved: List<FfiSavedHost>,
    ): String {
        val wanted = normalize(typed)
        val nearbyAddress =
            nearby
                .filter { device -> device.deviceId?.let(::normalize) == wanted }
                .flatMap { it.addresses }
                .minByOrNull { if (it.startsWith("[")) 1 else 0 }
        val savedAddress = saved.firstOrNull { normalize(it.deviceId) == wanted }?.address
        return nearbyAddress ?: savedAddress ?: typed
    }

    /** "k7qm 2xad-4ftr" and "K7QM-2XAD-4FTR" are the same device ID. */
    fun normalize(text: String): String = text.filter { it.isLetterOrDigit() }.uppercase()
}
