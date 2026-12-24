package com.crossdesk.android.files

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.ByteArrayInputStream
import java.io.IOException
import java.io.InputStream

class ChosenBytesTest {
    private val content = ByteArray(10) { it.toByte() }
    private var opened = 0
    private var closed = 0

    /** Gives a few bytes at once and does not always skip: other apps keep the files, and theirs do that. */
    private inner class SlowStream : InputStream() {
        private val bytes = ByteArrayInputStream(content)
        private var skips = 0

        override fun read() = bytes.read()

        override fun read(
            target: ByteArray,
            offset: Int,
            length: Int,
        ) = bytes.read(target, offset, minOf(length, 3))

        override fun skip(count: Long) = if (skips++ % 2 == 0) 0 else bytes.skip(minOf(count, 2))

        override fun close() {
            closed++
        }
    }

    private val file =
        ChosenBytes {
            opened++
            SlowStream()
        }

    private fun bytes(range: IntRange) = content.sliceArray(range)

    @Test
    fun readsFromTheStartToTheEndWithoutOpeningTheFileAgain() {
        assertArrayEquals(bytes(0..3), file.read(0u, 4u))
        assertArrayEquals(bytes(4..7), file.read(4u, 4u))
        assertArrayEquals(bytes(8..9), file.read(8u, 4u))
        assertArrayEquals(ByteArray(0), file.read(10u, 4u))
        assertEquals(1, opened)
    }

    @Test
    fun opensTheFileAgainToReadAtAnotherPlace() {
        file.read(0u, 4u)

        assertArrayEquals(bytes(7..9), file.read(7u, 3u))
        assertArrayEquals(bytes(1..2), file.read(1u, 2u))

        assertEquals(3, opened)
        assertEquals(2, closed)
    }

    @Test
    fun thereIsNothingBehindTheEnd() {
        assertArrayEquals(ByteArray(0), file.read(25u, 4u))
    }

    @Test
    fun aFileThatCannotBeReadGivesNothing() {
        assertNull(ChosenBytes { null }.read(0u, 4u))
        assertNull(ChosenBytes { throw SecurityException("It is not yours.") }.read(0u, 4u))
        assertNull(ChosenBytes { BrokenStream() }.read(0u, 4u))
    }

    @Test
    fun isClosedForGood() {
        file.read(0u, 4u)

        file.letGo()

        assertEquals(1, closed)
        assertNull(file.read(4u, 4u))
        assertEquals(1, opened)
    }

    @Test
    fun aFileThatCannotBeClosedIsLeftAlone() {
        val file = ChosenBytes { BrokenStream() }
        file.read(0u, 4u)

        file.letGo()
    }

    private class BrokenStream : InputStream() {
        override fun read(): Int = throw IOException("The cloud is away.")

        override fun close(): Unit = throw IOException("The cloud is away.")
    }
}
