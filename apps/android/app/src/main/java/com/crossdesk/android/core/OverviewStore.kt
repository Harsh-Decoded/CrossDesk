package com.crossdesk.android.core

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.crossdesk_ffi.AppListener
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FileRow
import uniffi.crossdesk_ffi.Overview

/** Remembers that something changed. The core calls it from any thread, also from inside a call to it. */
class ChangeMark : AppListener {
    // One mark is enough, however often something changed.
    private val marks = Channel<Unit>(Channel.CONFLATED)

    override fun changed() {
        marks.trySend(Unit)
    }

    /** The pages of a phone show no files. */
    override fun file(row: FileRow) = Unit

    suspend fun waitForChange() = marks.receive()
}

/** Everything the pages show, as the core last told it. */
class OverviewStore(
    private val core: CrossDeskCore,
    private val mark: ChangeMark,
    private val worker: CoroutineDispatcher,
    private val addresses: () -> List<String>,
) {
    private val _overview = MutableStateFlow(core.overview(addresses()))
    val overview: StateFlow<Overview> = _overview.asStateFlow()
    private val oneAtATime = Mutex()

    /** Runs as long as the app. */
    suspend fun follow() {
        while (true) {
            mark.waitForChange()
            renew()
        }
    }

    /** Asks the core again, and waits for the answer. */
    suspend fun renew() =
        oneAtATime.withLock {
            _overview.value = withContext(worker) { core.overview(addresses()) }
        }
}
