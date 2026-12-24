package com.crossdesk.android.core

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.crossdesk_ffi.AppListener
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FileRow
import uniffi.crossdesk_ffi.Overview

/**
 * Remembers that something changed, and passes on the lines about files. The core calls it from any thread, also from inside a
 * call to it.
 */
class ChangeMark : AppListener {
    // One mark is enough, however often something changed.
    private val marks = Channel<Unit>(Channel.CONFLATED)

    // Every line counts, so whoever listens gets all of them, in order. The core must not wait for that.
    private val _files = MutableSharedFlow<FileRow>(extraBufferCapacity = Channel.UNLIMITED)
    val files: SharedFlow<FileRow> = _files.asSharedFlow()

    override fun changed() {
        marks.trySend(Unit)
    }

    override fun file(row: FileRow) {
        _files.tryEmit(row)
    }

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
