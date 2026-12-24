package com.crossdesk.android.viewer

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import uniffi.crossdesk_ffi.ChosenFile
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FileRow
import uniffi.crossdesk_ffi.RemoteSession

/** The lines about the files of one session, and what their buttons do. The core decides which lines there are. */
class SessionFiles(
    private val core: CrossDeskCore,
    private val session: RemoteSession,
) {
    private val sessionId = session.id()
    private val _lines = MutableStateFlow(core.overview(emptyList()).files.filter { it.sessionId == sessionId })
    val lines: StateFlow<List<FileRow>> = _lines.asStateFlow()

    /** Others can control this phone meanwhile. Their files have no line here. */
    fun show(row: FileRow) {
        if (row.sessionId != sessionId) return
        _lines.update { lines ->
            when {
                row.over -> lines.filter { it.id != row.id }
                lines.any { it.id == row.id } -> lines.map { if (it.id == row.id) row else it }
                else -> lines + row
            }
        }
    }

    /** If files cannot be pasted now, a line that says why comes by itself. */
    fun canChoose() = session.canOfferFiles()

    fun offer(files: List<ChosenFile>) = session.offerFiles(files)

    fun paste() = session.pasteFiles()

    fun save(freeBytes: ULong?) = session.saveFiles(freeBytes)

    fun stop(row: FileRow) = session.stopFile(row.id)

    /** The core does not tell of every line that is closed, so it goes right here. */
    fun close(row: FileRow) {
        _lines.update { lines -> lines.filter { it.id != row.id } }
        core.closeFile(row.id)
    }
}
