package com.crossdesk.android.core

import android.content.Context
import android.net.ConnectivityManager
import java.net.Inet4Address

/** The IPv4 addresses of this phone on its current network, for "reach it at". */
object NetworkAddresses {
    fun current(context: Context): List<String> {
        val connectivity = context.getSystemService(ConnectivityManager::class.java) ?: return emptyList()
        val network = connectivity.activeNetwork ?: return emptyList()
        val links = connectivity.getLinkProperties(network) ?: return emptyList()
        return links.linkAddresses
            .map { it.address }
            .filter { it is Inet4Address && !it.isLoopbackAddress && !it.isLinkLocalAddress }
            .mapNotNull { it.hostAddress }
    }
}
