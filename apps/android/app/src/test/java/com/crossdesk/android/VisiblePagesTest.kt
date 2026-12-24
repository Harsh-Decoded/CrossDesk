package com.crossdesk.android

import org.junit.Assert.assertEquals
import org.junit.Test

class VisiblePagesTest {
    private val told = mutableListOf<Boolean>()
    private val pages = VisiblePages { told += it }

    @Test
    fun theAppIsHiddenWhenItsPageStops() {
        pages.started()
        pages.stopped(isBuiltAgain = false)
        assertEquals(listOf(true, false), told)
    }

    @Test
    fun aNewPageThatStartsBeforeTheOldOneStopsStaysVisible() {
        pages.started()
        pages.started()
        pages.stopped(isBuiltAgain = false)
        assertEquals(true, told.last())

        pages.stopped(isBuiltAgain = false)
        assertEquals(false, told.last())
    }

    @Test
    fun turningThePhoneLeavesNoGap() {
        pages.started()
        pages.stopped(isBuiltAgain = true)
        pages.started()
        assertEquals(listOf(true, true), told)

        pages.stopped(isBuiltAgain = false)
        assertEquals(false, told.last())
    }
}
