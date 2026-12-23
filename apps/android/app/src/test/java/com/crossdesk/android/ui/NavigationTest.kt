package com.crossdesk.android.ui

import com.crossdesk.android.FakeCore
import com.crossdesk.android.WORDS
import com.crossdesk.android.device
import com.crossdesk.android.ui.home.DeviceSearch
import com.crossdesk.android.viewer.Target
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.Found

class NavigationTest {
    private val core = FakeCore()
    private val connected = mutableListOf<Target>()
    private val navigation = Navigation(core, WORDS) { connected += it }

    @Test
    fun connectsToTheOneDeviceThatWasTyped() {
        core.found = Found.One("AAAA", "Front desk", "windows")

        navigation.type("front desk")
        navigation.connectToTyped()

        assertEquals(listOf(Target("AAAA", "Front desk", "windows")), connected)
    }

    @Test
    fun severalDevicesWithOneNameHaveToBeChosen() {
        core.found = Found.Several(listOf("AAAA", "BBBB"))

        navigation.type("laptop")
        navigation.connectToTyped()

        val search = navigation.search.value
        assertTrue(connected.isEmpty())
        assertEquals(WORDS.severalFound, search.problem)
        assertTrue(search.shows(device("BBBB")))
        assertFalse(search.shows(device("CCCC", name = "laptop")))
    }

    @Test
    fun typingOnRemovesTheProblem() {
        core.problem = "This is no ID and no address."

        navigation.type("???")
        navigation.connectToTyped()
        assertEquals("This is no ID and no address.", navigation.search.value.problem)

        navigation.type("???1")
        assertEquals(DeviceSearch("???1"), navigation.search.value)
    }

    @Test
    fun anotherPageEmptiesTheSearch() {
        navigation.type("front")
        navigation.open(Place.Settings)
        navigation.back()

        assertEquals(Place.Home, navigation.place.value)
        assertFalse(navigation.search.value.isTyped)
    }

    @Test
    fun theSearchLooksAtNamesAndIdsInAnyCase() {
        val desk = device("K7QM-2F8X-VN4T", name = "Front desk")

        assertTrue(DeviceSearch(" FRONT ").shows(desk))
        assertTrue(DeviceSearch("k7qm").shows(desk))
        assertFalse(DeviceSearch("till").shows(desk))
    }
}
