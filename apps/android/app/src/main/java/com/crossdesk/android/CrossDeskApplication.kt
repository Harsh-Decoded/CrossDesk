package com.crossdesk.android

import android.app.Application
import android.content.Context
import android.net.wifi.WifiManager
import android.os.Build
import com.crossdesk.android.core.AndroidClipboard
import uniffi.crossdesk_ffi.CrossDeskCore

/** Owns the single CrossDesk core for the whole app process. */
class CrossDeskApplication : Application() {
    val core: CrossDeskCore by lazy {
        CrossDeskCore(filesDir.absolutePath, deviceName(), AndroidClipboard(this))
    }

    val preferences: AppPreferences by lazy { AppPreferences(this) }

    private var multicastLock: WifiManager.MulticastLock? = null

    override fun onCreate() {
        super.onCreate()
        // Wi-Fi drivers drop multicast unless an app asks for it; mDNS discovery needs it.
        val wifi = getSystemService(Context.WIFI_SERVICE) as WifiManager
        multicastLock =
            wifi.createMulticastLock("crossdesk-mdns").apply {
                setReferenceCounted(false)
                acquire()
            }
    }

    private fun deviceName(): String = "${Build.MANUFACTURER} ${Build.MODEL}".trim()
}

val Context.crossDesk: CrossDeskCore
    get() = (applicationContext as CrossDeskApplication).core

val Context.appPreferences: AppPreferences
    get() = (applicationContext as CrossDeskApplication).preferences
