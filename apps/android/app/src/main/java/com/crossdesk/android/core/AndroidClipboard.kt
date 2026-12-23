package com.crossdesk.android.core

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Handler
import android.os.Looper
import uniffi.crossdesk_ffi.ClipboardBridge
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit

/**
 * Clipboard access for the core. Android only lets the foreground app read the
 * clipboard, so reads return null while CrossDesk is in the background.
 */
class AndroidClipboard(
    context: Context,
) : ClipboardBridge {
    private val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
    private val main = Handler(Looper.getMainLooper())

    override fun readText(): String? {
        val result = CompletableFuture<String?>()
        main.post {
            val clip = clipboard.primaryClip
            result.complete(
                clip
                    ?.takeIf { it.itemCount > 0 }
                    ?.getItemAt(0)
                    ?.text
                    ?.toString(),
            )
        }
        return runCatching { result.get(TIMEOUT_MS, TimeUnit.MILLISECONDS) }.getOrNull()
    }

    override fun writeText(text: String) {
        main.post {
            try {
                clipboard.setPrimaryClip(ClipData.newPlainText("CrossDesk", text))
            } catch (_: RuntimeException) {
                // Android refuses a very long text. Then the clipboard stays as it was.
            }
        }
    }

    private companion object {
        const val TIMEOUT_MS = 500L
    }
}
