package com.crossdesk.android.ui

import com.crossdesk.android.device
import com.crossdesk.android.overview
import com.crossdesk.android.person
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class PlacesTest {
    private val desk = device("AAAA")
    private val till = device("BBBB")

    @Test
    fun aDeviceThatIsConnectedShowsThePersonAtIt() {
        val person = person("s1", desk.id)
        val overview = overview(persons = listOf(person), near = listOf(desk))

        assertEquals(ShownPage.AboutPerson(person), shownPage(Place.OtherDevice(desk.id), overview, canBeSeen = true))
    }

    @Test
    fun theSameDeviceTwiceShowsTheSessionThatWasOpened() {
        val first = person("s1", desk.id)
        val second = person("s2", desk.id)
        val overview = overview(persons = listOf(first, second))

        assertEquals(ShownPage.AboutPerson(second), shownPage(Place.OtherDevice(desk.id, "s2"), overview, canBeSeen = true))
    }

    @Test
    fun aPersonWhoLeavesGivesWayToTheDevice() {
        val overview = overview(saved = listOf(desk))

        assertEquals(ShownPage.AboutDevice(desk), shownPage(Place.OtherDevice(desk.id, "s1"), overview, canBeSeen = true))
    }

    @Test
    fun aDeviceThatIsGoneGivesWayToTheFirstPage() {
        assertEquals(ShownPage.Home, shownPage(Place.OtherDevice(desk.id), overview(), canBeSeen = true))
    }

    @Test
    fun anAppThatOnlyConnectsHasNoPagesAboutVisitors() {
        assertEquals(ShownPage.Home, shownPage(Place.Access, overview(), canBeSeen = false))
        assertEquals(ShownPage.Home, shownPage(Place.Activity, overview(), canBeSeen = false))
        assertEquals(ShownPage.Settings, shownPage(Place.Settings, overview(), canBeSeen = false))
    }

    @Test
    fun connectedDevicesAreNotInTheList() {
        val overview = overview(persons = listOf(person("s1", desk.id)), near = listOf(desk), saved = listOf(till))

        assertEquals(listOf(till), listedDevices(overview))
    }

    @Test
    fun backLeadsToTheFirstPageAndThenOutOfTheApp() {
        assertEquals(Place.Settings, placeBefore(Place.Activity))
        assertEquals(Place.Home, placeBefore(Place.Settings))
        assertEquals(Place.Home, placeBefore(Place.OtherDevice(desk.id)))
        assertNull(placeBefore(Place.Home))
    }
}
