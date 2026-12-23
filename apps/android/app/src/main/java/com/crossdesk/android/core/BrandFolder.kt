package com.crossdesk.android.core

import android.content.res.AssetManager
import uniffi.crossdesk_ffi.PhoneFiles
import java.io.IOException

/** The folder "brand" in the assets of the app. Without one it is CrossDesk's own brand. */
class BrandFolder(
    private val assets: AssetManager,
) : PhoneFiles {
    override fun read(fileName: String): ByteArray? =
        try {
            assets.open("$FOLDER/$fileName").use { it.readBytes() }
        } catch (_: IOException) {
            null
        }

    private companion object {
        const val FOLDER = "brand"
    }
}
