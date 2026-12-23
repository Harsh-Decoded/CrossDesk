package com.crossdesk.android

import android.app.Application
import android.content.Context
import android.net.wifi.WifiManager

/** Starts the core once for the whole app. */
class CrossDeskApplication : Application() {
    val start: AppStart by lazy { startApp(this) }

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
}

val Context.appStart: AppStart
    get() = (applicationContext as CrossDeskApplication).start

/** Nothing, if the core could not start. */
val Context.runningApp: RunningApp?
    get() = (appStart as? AppStart.Ready)?.app
