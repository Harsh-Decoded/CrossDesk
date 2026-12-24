package com.crossdesk.android.files

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import java.io.ByteArrayInputStream

class ChosenFilesTest {
    private val content = ByteArray(100_000)

    @Test
    fun takesWhatAndroidTells() {
        val file = chosenFile(FileFacts("plan.pdf", 48, 1_798_051_887_512)) { error("There is no need to read it yet.") }

        assertEquals("plan.pdf", file.name)
        assertEquals(48uL, file.size)
        assertEquals(1_798_051_887uL, file.modified)
    }

    @Test
    fun countsTheBytesIfAndroidDoesNotKnowThem() {
        listOf(null, 0L, -1L).forEach { size ->
            val file = chosenFile(FileFacts("plan.pdf", size)) { ByteArrayInputStream(content) }

            assertEquals(100_000uL, file.size)
            assertArrayEquals(content, file.contents.read(0u, 200_000u))
        }
    }

    @Test
    fun anEmptyFileStaysEmpty() {
        assertEquals(0uL, chosenFile(FileFacts("notes.txt", 0)) { ByteArrayInputStream(ByteArray(0)) }.size)
    }

    @Test
    fun aFileThatCannotBeReadIsNotTakenForAnEmptyOne() {
        val file = chosenFile(FileFacts("plan.gdoc")) { throw SecurityException("It is not yours.") }

        assertEquals("plan.gdoc", file.name)
        assertEquals(1uL, file.size)
        assertNull(file.contents.read(0u, 1u))
    }

    @Test
    fun whatNobodyKnowsStaysOpen() {
        val file = chosenFile(FileFacts(modifiedMs = 0)) { null }

        assertEquals("", file.name)
        assertNull(file.modified)
    }
}
