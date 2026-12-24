package com.crossdesk.android.core

import com.crossdesk.android.FakeCore
import com.crossdesk.android.LateWorker
import com.crossdesk.android.device
import com.crossdesk.android.fileRow
import com.crossdesk.android.overview
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.crossdesk_ffi.FileRow

private const val MANY = 1000

class OverviewStoreTest {
    private val core = FakeCore()
    private val mark = ChangeMark()
    private val store = OverviewStore(core, mark, Dispatchers.Unconfined) { emptyList() }

    @Test
    fun asksTheCoreAgainWhenItSaysThatSomethingChanged() {
        val scope = CoroutineScope(Dispatchers.Unconfined)
        scope.launch { store.follow() }
        core.overview = overview(near = listOf(device("AAAA")))
        assertEquals(overview(), store.overview.value)

        mark.changed()

        assertEquals(core.overview, store.overview.value)
        scope.cancel()
    }

    @Test
    fun passesOnEveryLineAboutFilesInOrder() {
        val passedOn = mutableListOf<FileRow>()
        val worker = LateWorker()
        val scope = CoroutineScope(worker)
        scope.launch { mark.files.collect { passedOn += it } }
        worker.doIt()
        // Many more than the ones that a listener usually has waiting.
        val rows = List(MANY) { fileRow("plan", note = "$it of $MANY MB") }

        rows.forEach(mark::file)
        worker.doIt()

        assertEquals(rows, passedOn)
        scope.cancel()
    }
}
