package com.crossdesk.android.files

/** As in the core. More files with one name than this are a mistake somewhere. */
private const val TOO_MANY = 1000

/** No system allows these in a name. */
private const val FORBIDDEN = "<>:\"/\\|?*"

/** "plan.pdf", then "plan (2).pdf", "plan (3).pdf". */
fun numberedFiles(name: String): Sequence<String> {
    val dot = name.lastIndexOf('.')
    val stem = if (dot > 0) name.substring(0, dot) else name
    val extension = name.removePrefix(stem)
    return numbers().map { number -> "$stem$number$extension" }
}

/** "Plans 1.2", then "Plans 1.2 (2)": a folder has no extension. */
fun numberedFolders(name: String): Sequence<String> = numbers().map { number -> "$name$number" }

private fun numbers(): Sequence<String> = sequenceOf("") + (2 until TOO_MANY).asSequence().map { " ($it)" }

/** The name of a company as the name of a folder. A dot at the start would hide it. */
fun folderName(company: String): String =
    company
        .filterNot { it in FORBIDDEN || it.isISOControl() }
        .trim { it == '.' || it.isWhitespace() }
        .ifEmpty { "CrossDesk" }

/** The folder that people look into to find what was saved: "Download/CrossDesk" for "Download/CrossDesk/plan.pdf". */
fun folderOf(paths: List<String>): String? = paths.firstOrNull()?.substringBeforeLast('/', "")?.ifEmpty { null }
