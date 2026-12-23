package com.crossdesk.android.look

import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import uniffi.crossdesk_ffi.FontFile
import uniffi.crossdesk_ffi.Look
import java.io.File

/** The two weights of the design. A variable font has both in one file. */
private val WEIGHTS = listOf(FontWeight.Normal, FontWeight.SemiBold)
private const val EVERY_WEIGHT: UShort = 0u

/** The fonts of the brand folder. Android reads fonts from files, so they are written to [folder]. */
fun loadFonts(
    look: Look,
    files: List<FontFile>,
    folder: File,
): BrandFonts {
    val body = family(look.font, files, folder)
    val heading = if (look.headingFont == null) body else family(look.headingFont, files, folder)
    return BrandFonts(body, heading)
}

/** Without a file in the brand folder it is the font of the phone. */
private fun family(
    name: String?,
    files: List<FontFile>,
    folder: File,
): FontFamily {
    val fonts =
        files.filter { it.family == name }.flatMap { font ->
            val file = written(font, folder)
            val weights = if (font.weight == EVERY_WEIGHT) WEIGHTS else listOf(FontWeight(font.weight.toInt()))
            weights.map { weight -> Font(file, weight) }
        }
    return if (fonts.isEmpty()) FontFamily.Default else FontFamily(fonts)
}

private fun written(
    font: FontFile,
    folder: File,
): File {
    folder.mkdirs()
    // Not named after the family: that is text from the brand file, and could be a path.
    val file = File(folder, "${font.data.contentHashCode()}.font")
    // It is too short if the app was closed while it wrote the file.
    if (file.length() != font.data.size.toLong()) file.writeBytes(font.data)
    return file
}
