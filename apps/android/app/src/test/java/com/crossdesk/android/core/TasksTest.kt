package com.crossdesk.android.core

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiException

class TasksTest {
    private val tasks = Tasks(CoroutineScope(Dispatchers.Unconfined), Dispatchers.Unconfined)
    private var isDone = false

    @Test
    fun goesOnWhenTheTaskWorked() {
        tasks.start(Subject.FORGET, then = { isDone = true }) { }

        assertTrue(isDone)
        assertNull(tasks.problem.value)
    }

    @Test
    fun aProblemShowsBesideWhatItIsAboutAndStopsThere() {
        tasks.start(Subject.FORGET, then = { isDone = true }) { throw FfiException.Failed("No space left.") }

        assertFalse(isDone)
        assertEquals("No space left.", tasks.problem.value.about(Subject.FORGET))
        assertNull(tasks.problem.value.about(Subject.THEME))
    }

    @Test
    fun theNextTaskRemovesTheProblem() {
        tasks.start(Subject.THEME) { throw FfiException.Failed("No space left.") }
        tasks.start(Subject.FILES) { }

        assertNull(tasks.problem.value)
    }
}
