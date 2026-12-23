package com.crossdesk.android.core

import android.content.Context
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import java.net.Inet4Address

/** The IPv4 addresses of this phone on its current network, where others reach it. */
object NetworkAddresses {
    fun current(context: Context): List<String> {
        val connectivity = context.getSystemService(ConnectivityManager::class.java)
        val network = connectivity.activeNetwork ?: return emptyList()
        val links = connectivity.getLinkProperties(network) ?: return emptyList()
        return links.linkAddresses
            .map { it.address }
            .filter { it is Inet4Address && !it.isLoopbackAddress && !it.isLinkLocalAddress }
            .mapNotNull { it.hostAddress }
    }

    /** Calls [changed] whenever the phone moves to another network, or gets another address. */
    fun onChange(
        context: Context,
        changed: () -> Unit,
    ) {
        val callback =
            object : ConnectivityManager.NetworkCallback() {
                override fun onLinkPropertiesChanged(
                    network: Network,
                    linkProperties: LinkProperties,
                ) = changed()

                override fun onLost(network: Network) = changed()
            }
        context.getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(callback)
    }
}
