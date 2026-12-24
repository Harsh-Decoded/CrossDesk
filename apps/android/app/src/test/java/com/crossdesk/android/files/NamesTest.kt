package com.crossdesk.android.files

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class NamesTest {
    private fun secondFile(name: String) = numberedFiles(name).elementAt(1)

    @Test
    fun aTakenNameGetsANumberBeforeItsExtension() {
        assertEquals(listOf("plan.pdf", "plan (2).pdf", "plan (3).pdf"), numberedFiles("plan.pdf").take(3).toList())
        assertEquals("notes (2)", secondFile("notes"))
        assertEquals("archive.tar (2).gz", secondFile("archive.tar.gz"))
        assertEquals(".profile (2)", secondFile(".profile"))
    }

    @Test
    fun theNumberOfAFolderIsAtItsEnd() {
        assertEquals(listOf("Plans 1.2", "Plans 1.2 (2)"), numberedFolders("Plans 1.2").take(2).toList())
    }

    @Test
    fun theFolderIsCalledLikeTheCompany() {
        assertEquals("CrossDesk", folderName("CrossDesk"))
        assertEquals("North & Sons", folderName(" North & Sons. "))
        assertEquals("ACDC", folderName("../AC/DC\n"))
        assertEquals("CrossDesk", folderName("..."))
    }

    @Test
    fun showsTheFolderAroundWhatWasSaved() {
        assertEquals("Download/CrossDesk", folderOf(listOf("Download/CrossDesk/plan.pdf", "Download/CrossDesk/Plans")))
        assertNull(folderOf(emptyList()))
        assertNull(folderOf(listOf("plan.pdf")))
    }
}
