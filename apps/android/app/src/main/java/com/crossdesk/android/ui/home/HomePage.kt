package com.crossdesk.android.ui.home

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.Icon
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.ui.Place
import com.crossdesk.android.ui.listedDevices
import com.crossdesk.android.ui.parts.PageContent
import com.crossdesk.android.ui.parts.PageNote
import com.crossdesk.android.ui.parts.Problem
import uniffi.crossdesk_ffi.Access
import uniffi.crossdesk_ffi.Device
import uniffi.crossdesk_ffi.Overview

private const val FIRST_START =
    "Computers you connect to stay here. Others on your network show up by themselves."

/** What the first page can do beside opening another one. */
class SearchActions(
    val onType: (String) -> Unit,
    val onConnect: () -> Unit,
)

/** The first page: the field to connect, this phone, and the other devices. */
@Composable
fun HomePage(
    overview: Overview,
    access: Access,
    search: DeviceSearch,
    actions: SearchActions,
    onOpen: (Place) -> Unit,
) {
    val brand = LocalLook.current.brand
    val devices = if (brand.look.canConnect) listedDevices(overview).filter(search::shows) else emptyList()
    val open = { device: Device -> onOpen(Place.OtherDevice(device.id)) }

    Column(Modifier.fillMaxSize()) {
        HomeHeader(search, actions, onSettings = { onOpen(Place.Settings) })
        PageContent {
            search.problem?.let { Problem(it, Modifier.padding(horizontal = 16.dp)) }
            if (brand.look.canBeSeen) ThisPhone(overview.here, access, onAccess = { onOpen(Place.Access) })
            DeviceGroup("On your network", devices.filter { it.near }, open)
            DeviceGroup("Saved", devices.filterNot { it.near }, open)
            if (search.isTyped && devices.isEmpty()) PageNote(brand.words.nothingFound)
            if (isFirstStart(overview) && !search.isTyped && brand.look.canConnect) PageNote(FIRST_START)
            brand.look.help?.let { HelpLine(it) }
        }
    }
}

private fun isFirstStart(overview: Overview) = with(overview.devices) { (near + saved).none { it.saved } }

/** Whom to ask, from the brand file. */
@Composable
private fun HelpLine(text: String) {
    Row(
        modifier = Modifier.padding(horizontal = 16.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.Top,
    ) {
        Icon(AppIcon.HELP, 22.dp)
        Text(text)
    }
}
