package com.crossdesk.android.files

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.PhoneException
import java.io.IOException

private const val FOLDER = "Download/CrossDesk"

class ReceivedFilesTest {
    private val shelf = FakeShelf()
    private val received = ReceivedFiles(shelf, FOLDER)

    @Test
    fun aFileIsSeenWhenItIsComplete() {
        val file = received.begin("plan.pdf")
        file.write(byteArrayOf(1, 2))
        file.write(byteArrayOf(3))
        assertTrue(shelf.shown.isEmpty())

        assertEquals("$FOLDER/plan.pdf", file.finish())
        assertEquals(listOf<Byte>(1, 2, 3), shelf.shown["$FOLDER/plan.pdf"])
    }

    @Test
    fun anEmptyFileArrivesToo() {
        received.begin("notes.txt").finish()

        assertEquals(emptyList<Byte>(), shelf.shown["$FOLDER/notes.txt"])
    }

    @Test
    fun aFileThatDoesNotReachTheStorageIsNotSeen() {
        val file = received.begin("plan.pdf")
        file.write(byteArrayOf(1))
        shelf.problem = IOException("no space left")

        assertThrows(PhoneException.Failed::class.java) { file.finish() }
        assertTrue(shelf.shown.isEmpty())
    }

    @Test
    fun aTakenNameGetsANumber() {
        received.begin("plan.pdf").finish()

        assertEquals("$FOLDER/plan (2).pdf", received.begin("plan.pdf").finish())
        assertEquals("$FOLDER/plan (3).pdf", received.begin("plan.pdf").finish())
    }

    @Test
    fun twoFilesOnTheirWayDoNotGetTheSameName() {
        val first = received.begin("plan.pdf")
        val second = received.begin("plan.pdf")

        assertEquals("$FOLDER/plan (2).pdf", second.finish())
        assertEquals("$FOLDER/plan.pdf", first.finish())
    }

    @Test
    fun aNameThatAnotherAppTakesMeanwhileIsLeftToIt() {
        val file = received.begin("plan.pdf")
        file.write(byteArrayOf(1))
        shelf.shown["$FOLDER/plan.pdf"] = listOf(9)

        assertEquals("$FOLDER/plan (2).pdf", file.finish())
        assertEquals(listOf<Byte>(9), shelf.shown["$FOLDER/plan.pdf"])
    }

    @Test
    fun aFolderKeepsItsFilesTogether() {
        assertEquals("$FOLDER/Plans", received.newFolder("Plans").place)
        val second = received.newFolder("Plans")
        val below = second.downloads.newFolder("Roof")

        assertEquals("$FOLDER/Plans (2)", second.place)
        assertEquals("$FOLDER/Plans (2)/Roof", below.place)
        assertEquals("$FOLDER/Plans (2)/Roof/plan.pdf", below.downloads.begin("plan.pdf").finish())
    }

    @Test
    fun aFileThatIsNotWantedAnyMoreGoes() {
        val file = received.begin("plan.pdf")

        file.discard()

        assertTrue(shelf.hidden.isEmpty())
        assertTrue(shelf.shown.isEmpty())
    }

    @Test
    fun whatAnEndedAppLeftGoesOnceAndBeforeTheFirstNewFile() {
        shelf.hidden += "$FOLDER/half.zip"

        val file = received.begin("plan.pdf")
        received.deleteLeftovers()
        received.newFolder("Plans").downloads.begin("roof.pdf")

        assertEquals(setOf("$FOLDER/plan.pdf", "$FOLDER/Plans/roof.pdf"), shelf.hidden)
        assertEquals("$FOLDER/plan.pdf", file.finish())
    }

    @Test
    fun theReasonOfAProblemDoesNotNameTheFile() {
        val file = received.begin("secret plan.pdf")
        shelf.problem = IOException("secret plan.pdf: no space left")
        val full = assertThrows(PhoneException.Failed::class.java) { file.write(byteArrayOf(1)) }
        shelf.problem = IllegalStateException("secret plan.pdf: no such storage")
        val gone = assertThrows(PhoneException.Failed::class.java) { received.begin("secret plan.pdf") }

        assertFalse(full.message.orEmpty().contains("secret"))
        assertFalse(gone.message.orEmpty().contains("secret"))
    }
}

/** Android's downloads, without Android. */
private class FakeShelf : DownloadShelf {
    /** What everybody sees, by its place. */
    val shown = mutableMapOf<String, List<Byte>>()
    val hidden = mutableSetOf<String>()
    private val folders = mutableSetOf<String>()
    var problem: Exception? = null

    private fun isTaken(place: String) = place in shown || place in hidden || place in folders

    override fun begin(
        folder: String,
        name: String,
    ): HiddenFile? {
        problem?.let { throw it }
        val place = "$folder/$name"
        if (isTaken(place)) return null
        hidden += place
        return FakeFile(place, folder)
    }

    override fun makeFolder(
        folder: String,
        name: String,
    ): Boolean = !isTaken("$folder/$name") && folders.add("$folder/$name")

    override fun deleteHidden(folder: String) {
        hidden.removeIf { it.startsWith("$folder/") }
    }

    private inner class FakeFile(
        private val place: String,
        private val folder: String,
    ) : HiddenFile {
        private val content = mutableListOf<Byte>()
        private var isComplete = false

        override fun write(piece: ByteArray) {
            problem?.let { throw it }
            content += piece.toList()
        }

        override fun complete() {
            problem?.let { throw it }
            isComplete = true
        }

        override fun show(name: String): String? {
            check(isComplete) { "The phone could lose its power now." }
            val end = "$folder/$name"
            if (end in shown || end in folders) return null
            hidden -= place
            shown[end] = content
            return end
        }

        override fun delete() {
            hidden -= place
        }
    }
}
