package com.crossdesk.android.files

import uniffi.crossdesk_ffi.ChosenContents
import java.io.IOException
import java.io.InputStream

/**
 * What is in a chosen file. It is mostly read from the start to the end, and a file in a cloud cannot be read otherwise. So it
 * stays open, and is only opened again to go to another place.
 */
class ChosenBytes(
    private val open: () -> InputStream?,
) : ChosenContents {
    private var stream: InputStream? = null
    private var position = 0L
    private var isLetGo = false

    /** An exception would end the app, and any app can give the file. */
    @Synchronized
    override fun read(
        start: ULong,
        length: UInt,
    ): ByteArray? =
        try {
            // A read can have waited for the last call. It must not open the file again.
            if (isLetGo) null else streamAt(start.toLong())?.next(length.toInt())
        } catch (_: IOException) {
            unreadable()
        } catch (_: RuntimeException) {
            unreadable()
        }

    @Synchronized
    override fun letGo() {
        isLetGo = true
        closeStream()
    }

    private fun streamAt(start: Long): InputStream? {
        stream?.takeIf { position == start }?.let { return it }
        closeStream()
        return open()?.also {
            stream = it
            it.goTo(start)
            position = start
        }
    }

    /** Fewer bytes only at the end of the file. */
    private fun InputStream.next(length: Int): ByteArray {
        val bytes = ByteArray(length)
        var count = 0
        while (count < length) {
            val more = read(bytes, count, length - count)
            if (more < 0) break
            count += more
        }
        position += count
        return if (count == length) bytes else bytes.copyOf(count)
    }

    private fun unreadable(): ByteArray? {
        closeStream()
        return null
    }

    private fun closeStream() {
        try {
            stream?.close()
        } catch (_: IOException) {
            // Nobody needs it any more.
        } catch (_: RuntimeException) {
            // The same.
        }
        stream = null
    }
}

/** Stops at the end of the file, where nothing is left to read. */
private fun InputStream.goTo(start: Long) {
    var left = start
    while (left > 0) {
        val skipped = skip(left)
        if (skipped > 0) {
            left -= skipped
        } else {
            // Not every stream can skip, and none says that it is at the end.
            if (read() < 0) return
            left--
        }
    }
}
