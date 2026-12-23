package com.crossdesk.android.ui.parts

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import com.crossdesk.android.ui.LocalPhone
import kotlinx.coroutines.delay

private const val SAYS_COPIED_MS = 3000L

/** Copies [text], and says so for a moment. */
@Composable
fun CopyButton(text: String) {
    val phone = LocalPhone.current
    var isCopied by remember(text) { mutableStateOf(false) }
    AppButton(
        text = if (isCopied) "Copied" else "Copy",
        onClick = {
            phone.copy(text)
            isCopied = true
        },
        modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite },
        kind = ButtonKind.TEXT,
    )
    LaunchedEffect(isCopied) {
        if (!isCopied) return@LaunchedEffect
        delay(SAYS_COPIED_MS)
        isCopied = false
    }
}
