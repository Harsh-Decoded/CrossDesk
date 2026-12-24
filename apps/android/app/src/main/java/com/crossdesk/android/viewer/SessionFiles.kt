package com.crossdesk.android.viewer

import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import uniffi.crossdesk_ffi.ChosenFile
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FileRow
import uniffi.crossdesk_ffi.RemoteSession
import uniffi.crossdesk_ffi.Rights

/** The lines about the files of one session, and what their buttons do. The core decides which lines there are. */
class SessionFiles(
    private val core: CrossDeskCore,
    private val session: RemoteSession,
) {
    private val sessionId = session.id()
    private val _lines = MutableStateFlow(emptyList<FileRow>())
    val lines: StateFlow<List<FileRow>> = _lines.asStateFlow()

    private val _news = Channel<String>(Channel.BUFFERED)

    /** What a screen reader says: a start, an end or a problem, but not how far the files are. */
    val news: Flow<String> = _news.receiveAsFlow()

    /** Others can control this phone meanwhile. Their files have no line here. */
    fun show(row: FileRow) {
        if (row.sessionId != sessionId) return
        row.newsAfter(lines.value.find { it.id == row.id })?.let(_news::trySend)
        _lines.update { lines ->
            when {
                row.over -> lines.filter { it.id != row.id }
                lines.any { it.id == row.id } -> lines.map { if (it.id == row.id) row else it }
                else -> lines + row
            }
        }
    }

    /** The lines from before this session was on the screen. */
    fun showEarlier() = core.filesOf(sessionId).forEach(::show)

    /** Files go where the person there could paste them, too. A phone has no such place. */
    fun canBePasted(rights: Rights) = rights.control && !session.remote().isPhone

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

/** What there is to say when this line takes the place of [old]. */
private fun FileRow.newsAfter(old: FileRow?): String? = if (over) endAfter(old) else changeAfter(old)

private val FileRow.words get() = "$name. $note"

/** Only the end of files on their way is news. If the line says no more than before, how far they were is not true any more. */
private fun FileRow.endAfter(old: FileRow?): String? =
    when {
        old == null || !old.busy -> null
        note == old.note -> name
        else -> words
    }

/** While files are on their way, their line changes all the time. The same problem comes again when the person tries again. */
private fun FileRow.changeAfter(old: FileRow?): String? {
    val isNews = old == null || old.busy != busy || (!busy && words != old.words) || (problem && this == old)
    return words.takeIf { isNews }
}
