package com.crossdesk.android.ui

import uniffi.crossdesk_ffi.Device
import uniffi.crossdesk_ffi.Overview
import uniffi.crossdesk_ffi.Person

/** Where the person went. What is shown there also depends on what is true now: see [shownPage]. */
sealed interface Place {
    data object Home : Place

    data object Access : Place

    data object Activity : Place

    data object Settings : Place

    /** Another device. While it is connected to this phone, the page is about the person at it. */
    data class OtherDevice(
        val id: String,
        val sessionId: String? = null,
    ) : Place
}

sealed interface ShownPage {
    data object Home : ShownPage

    data object Access : ShownPage

    data object Activity : ShownPage

    data object Settings : ShownPage

    data class AboutDevice(
        val device: Device,
    ) : ShownPage

    data class AboutPerson(
        val person: Person,
    ) : ShownPage
}

/**
 * The page for a place. A device that is gone gives way to the first page. Without [canBeSeen], the
 * app only connects to others, so there is nothing to choose or to look up about visitors.
 */
fun shownPage(
    place: Place,
    overview: Overview,
    canBeSeen: Boolean,
): ShownPage =
    when (place) {
        Place.Home -> ShownPage.Home
        Place.Access -> if (canBeSeen) ShownPage.Access else ShownPage.Home
        Place.Activity -> if (canBeSeen) ShownPage.Activity else ShownPage.Home
        Place.Settings -> ShownPage.Settings
        is Place.OtherDevice -> aboutOther(place, overview)
    }

private fun aboutOther(
    place: Place.OtherDevice,
    overview: Overview,
): ShownPage {
    val persons = overview.people.persons
    val person =
        persons.firstOrNull { it.sessionId == place.sessionId }
            ?: persons.firstOrNull { it.deviceId == place.id }
    if (person != null) return ShownPage.AboutPerson(person)
    val device = listedDevices(overview).firstOrNull { it.id == place.id }
    return if (device == null) ShownPage.Home else ShownPage.AboutDevice(device)
}

/** Devices that are not connected now. */
fun listedDevices(overview: Overview): List<Device> {
    val connected = overview.people.persons.map { it.deviceId }
    return (overview.devices.near + overview.devices.saved).filter { it.id !in connected }
}

/** Where "Back" leads. Nothing before the first page: there, Android closes the app. */
fun placeBefore(place: Place): Place? =
    when (place) {
        Place.Home -> null
        Place.Activity -> Place.Settings
        else -> Place.Home
    }
