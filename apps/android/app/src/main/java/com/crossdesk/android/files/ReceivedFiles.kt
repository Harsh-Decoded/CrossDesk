package com.crossdesk.android.files

import uniffi.crossdesk_ffi.PhoneDownload
import uniffi.crossdesk_ffi.PhoneDownloads
import uniffi.crossdesk_ffi.PhoneException
import uniffi.crossdesk_ffi.PhoneFolder
import java.io.IOException

/** What [ReceivedFiles] needs from Android. A folder is written like "Download/CrossDesk/Plans". */
interface DownloadShelf {
    /** Starts a file that nobody else sees yet. Nothing, if the name is taken. */
    fun begin(
        folder: String,
        name: String,
    ): HiddenFile?

    /** Tells whether there is a new folder. If not, the name is taken. */
    fun makeFolder(
        folder: String,
        name: String,
    ): Boolean

    /** Deletes the hidden files of this app in [folder], and in the folders below it. */
    fun deleteHidden(folder: String)
}

interface HiddenFile {
    fun write(piece: ByteArray)

    /** Nothing more is written. Returns when a phone that loses its power now would still have all of it. */
    fun complete()

    /** Shows the file to everybody and returns its place. Nothing, if another file has got the name meanwhile. */
    fun show(name: String): String?

    fun delete()
}

/** Received files, in [folder] of the downloads, where people look for them. No file is ever replaced. */
class ReceivedFiles(
    private val shelf: DownloadShelf,
    private val folder: String,
) : PhoneDownloads {
    private val leftovers = lazy { shelf.deleteHidden(folder) }

    /** Files that were on their way when the app was ended. They go once, and before the first new file: that one is hidden, too. */
    fun deleteLeftovers() = leftovers.value

    override fun begin(name: String): PhoneDownload =
        saving {
            deleteLeftovers()
            val names = numberedFiles(name)
            names.firstNotNullOf { free ->
                shelf.begin(folder, free)?.let { file -> ReceivedFile(file, names.dropWhile { it != free }) }
            }
        }

    override fun newFolder(name: String): PhoneFolder =
        saving {
            deleteLeftovers()
            val free = numberedFolders(name).first { shelf.makeFolder(folder, it) }
            val place = "$folder/$free"
            PhoneFolder(ReceivedFiles(shelf, place), place)
        }
}

/** [names] are the ones it can get, the best one first. */
private class ReceivedFile(
    private val file: HiddenFile,
    private val names: Sequence<String>,
) : PhoneDownload {
    override fun write(piece: ByteArray) = saving { file.write(piece) }

    override fun finish(): String =
        saving {
            file.complete()
            names.firstNotNullOf(file::show)
        }

    override fun discard() = file.delete()
}

/** The core writes the reason into its log, so it must not name the file. */
private fun <T> saving(work: () -> T): T =
    try {
        work()
    } catch (_: IOException) {
        throw PhoneException.Failed("The file cannot be written.")
    } catch (_: RuntimeException) {
        throw PhoneException.Failed("Android does not take the file.")
    }
