package com.crossdesk.android.files

import android.content.ContentResolver
import android.database.Cursor
import android.net.Uri
import android.provider.DocumentsContract.Document
import android.provider.OpenableColumns
import uniffi.crossdesk_ffi.ChosenFile
import java.io.IOException
import java.io.InputStream

private const val ENOUGH_AT_ONCE = 64 * 1024
private const val MS_IN_A_SECOND = 1000

/** What Android tells about a file. The app that keeps the file may leave out anything. */
class FileFacts(
    val name: String? = null,
    val size: Long? = null,
    val modifiedMs: Long? = null,
)

/**
 * A file for the core. Nobody would try to read an empty one, and it would arrive empty without a word. So if the size cannot be
 * found out, because the file cannot be read, it counts as one byte. Then the core tries, and tells which file it could not read.
 */
fun chosenFile(
    facts: FileFacts,
    open: () -> InputStream?,
) = ChosenFile(
    name = facts.name.orEmpty(),
    size = (facts.size?.takeIf { it > 0 } ?: countBytes(open) ?: 1).toULong(),
    modified = facts.modifiedMs?.takeIf { it > 0 }?.let { (it / MS_IN_A_SECOND).toULong() },
    contents = ChosenBytes(open),
)

/** Nothing, if the file cannot be read. */
private fun countBytes(open: () -> InputStream?): Long? =
    try {
        open()?.use { stream ->
            val bytes = ByteArray(ENOUGH_AT_ONCE)
            generateSequence { stream.read(bytes).takeIf { it >= 0 } }.sumOf { it.toLong() }
        }
    } catch (_: IOException) {
        null
    } catch (_: RuntimeException) {
        null
    }

/** The files that the person chose in Android's list. Can take long: some are in a cloud. */
class ChosenFiles(
    private val resolver: ContentResolver,
) {
    fun lookAt(places: List<Uri>): List<ChosenFile> =
        places.map { place -> chosenFile(factsAbout(place)) { resolver.openInputStream(place) } }

    private fun factsAbout(place: Uri): FileFacts {
        val columns = arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE, Document.COLUMN_LAST_MODIFIED)
        val facts =
            try {
                resolver.query(place, columns, null, null, null)?.use { found -> if (found.moveToFirst()) found.facts() else null }
            } catch (_: RuntimeException) {
                // The app that keeps the file can fail in any way. The core has to tell which file it was.
                null
            }
        if (facts?.name != null) return facts
        // The end of the address often is the name.
        return FileFacts(place.lastPathSegment?.substringAfterLast('/'), facts?.size, facts?.modifiedMs)
    }

    private fun Cursor.facts() =
        FileFacts(
            name = column(OpenableColumns.DISPLAY_NAME)?.let(::getString),
            size = column(OpenableColumns.SIZE)?.let(::getLong),
            modifiedMs = column(Document.COLUMN_LAST_MODIFIED)?.let(::getLong),
        )

    private fun Cursor.column(name: String): Int? = getColumnIndex(name).takeIf { it >= 0 && !isNull(it) }
}
