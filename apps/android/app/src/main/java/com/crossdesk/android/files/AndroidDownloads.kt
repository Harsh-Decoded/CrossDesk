package com.crossdesk.android.files

import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.database.Cursor
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.os.StatFs
import android.os.storage.StorageManager
import android.provider.MediaStore
import android.provider.MediaStore.MediaColumns
import java.io.File
import java.io.FileOutputStream
import java.io.IOException

private val DOWNLOADS: Uri get() = MediaStore.Downloads.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)

/** Of an entry that is deleted at once. */
private const val ANY_NAME = "file"

/**
 * The downloads of this phone. They are entries in a list of Android, which needs no permission.
 *
 * If a name is taken, Android gives the file a number of its own, "plan (1).pdf". So it is only asked for names that are free.
 * Since Android 11, an app sees which names there are. On Android 10 it does not see the files of others, but a new entry gets
 * its name at once: if that is not the one asked for, the name is taken.
 */
class AndroidDownloads(
    context: Context,
) : DownloadShelf {
    private val resolver = context.contentResolver
    private val storage = context.getSystemService(StorageManager::class.java)
    private val seesNames = Build.VERSION.SDK_INT >= Build.VERSION_CODES.R

    /** Looking for a free name and taking it is one step, or two files could get the same one. */
    private val oneAtATime = Any()

    override fun begin(
        folder: String,
        name: String,
    ): HiddenFile? {
        synchronized(oneAtATime) {
            val entry = newEntry(folder, name) ?: return null
            val stream = open(entry)
            if (stream == null) {
                delete(entry)
                throw IOException("no file")
            }
            return Entry(entry, folder, stream)
        }
    }

    /** This makes the file. Until then, Android would give the same entry to a second file with the name. */
    private fun open(entry: Uri): FileOutputStream? =
        try {
            resolver.openFileDescriptor(entry, "w")?.let { ParcelFileDescriptor.AutoCloseOutputStream(it) }
        } catch (_: IOException) {
            null
        } catch (_: RuntimeException) {
            null
        }

    override fun makeFolder(
        folder: String,
        name: String,
    ): Boolean {
        synchronized(oneAtATime) {
            if (seesNames) {
                val place = fileAt(folder, name)
                if (place.exists()) return false
                if (!place.mkdirs()) throw IOException("no folder")
            } else {
                delete(newEntry(folder, name) ?: return false)
                // Android 10 makes a folder only for an entry in it. The folder stays when the entry goes.
                delete(insert("$folder/$name", ANY_NAME) ?: throw IOException("no folder"))
            }
            return true
        }
    }

    override fun deleteHidden(folder: String) {
        try {
            val entries =
                hiddenEntries()?.use { found ->
                    generateSequence { if (found.moveToNext()) found.getLong(0) to found.getString(1).orEmpty() else null }
                        .filter { (_, path) -> path.startsWith("$folder/") }
                        .map { (id, _) -> ContentUris.withAppendedId(DOWNLOADS, id) }
                        .toList()
                }
            entries?.forEach(::delete)
        } catch (_: RuntimeException) {
            // Without the storage there is nothing to delete, and new files must not fail because of old ones.
            return
        }
    }

    /** Other apps' hidden files are not among them. */
    private fun hiddenEntries(): Cursor? {
        val columns = arrayOf(MediaColumns._ID, MediaColumns.RELATIVE_PATH)
        if (seesNames) {
            val onlyHidden = Bundle().apply { putInt(MediaStore.QUERY_ARG_MATCH_PENDING, MediaStore.MATCH_ONLY) }
            return resolver.query(DOWNLOADS, columns, onlyHidden, null)
        }
        @Suppress("DEPRECATION") // The only way on Android 10.
        val withHidden = MediaStore.setIncludePending(DOWNLOADS)
        return resolver.query(withHidden, columns, "${MediaColumns.IS_PENDING} = 1", null, null)
    }

    /** Nothing, if the name is taken. */
    private fun newEntry(
        folder: String,
        name: String,
    ): Uri? =
        when {
            !seesNames -> newEntryOnAndroid10(folder, name)
            fileAt(folder, name).exists() -> null
            else -> insert(folder, name) ?: throw IOException("no entry")
        }

    private fun newEntryOnAndroid10(
        folder: String,
        name: String,
    ): Uri? {
        // Nothing, if another hidden file has the name.
        val entry = insert(folder, name) ?: return null
        if (placeOf(entry) == "$folder/$name") return entry
        delete(entry)
        return null
    }

    /** Android finds out the type from the name. Told a wrong one, it would add an extension. */
    private fun insert(
        folder: String,
        name: String,
    ): Uri? {
        val values =
            ContentValues().apply {
                put(MediaColumns.DISPLAY_NAME, name)
                put(MediaColumns.RELATIVE_PATH, folder)
                put(MediaColumns.IS_PENDING, 1)
            }
        return resolver.insert(DOWNLOADS, values)
    }

    private fun placeOf(entry: Uri): String? {
        val columns = arrayOf(MediaColumns.RELATIVE_PATH, MediaColumns.DISPLAY_NAME)
        return resolver.query(entry, columns, null, null, null)?.use { found ->
            if (found.moveToFirst()) "${found.getString(0).trimEnd('/')}/${found.getString(1)}" else null
        }
    }

    private fun fileAt(
        folder: String,
        name: String,
    ): File {
        val root = storage.primaryStorageVolume.directory ?: throw IOException("no storage")
        return File(root, "$folder/$name")
    }

    private fun delete(entry: Uri) {
        try {
            resolver.delete(entry, null, null)
        } catch (_: RuntimeException) {
            // It stays hidden. The next start of the app tries again.
            return
        }
    }

    private inner class Entry(
        private val entry: Uri,
        private val folder: String,
        private val stream: FileOutputStream,
    ) : HiddenFile {
        override fun write(piece: ByteArray) = stream.write(piece)

        override fun complete() {
            stream.fd.sync()
            stream.close()
        }

        override fun show(name: String): String? {
            val shown = ContentValues().apply { put(MediaColumns.IS_PENDING, 0) }
            synchronized(oneAtATime) {
                if (seesNames) {
                    if (fileAt(folder, name).exists()) return null
                    shown.put(MediaColumns.DISPLAY_NAME, name)
                }
                // Less than one: the file is gone, or Android's list stopped working meanwhile.
                if (resolver.update(entry, shown, null, null) != 1) throw IOException("no entry")
            }
            return placeOf(entry) ?: throw IOException("no entry")
        }

        override fun delete() {
            try {
                stream.close()
            } catch (_: IOException) {
                // What could not be written is deleted now.
            }
            delete(entry)
        }
    }
}

/** The room for downloads, if Android tells. The folder of this app lies in the same storage. */
fun freeBytes(context: Context): ULong? {
    val folder = context.getExternalFilesDir(null) ?: return null
    return try {
        StatFs(folder.path).availableBytes.toULong()
    } catch (_: IllegalArgumentException) {
        null
    }
}
