package com.crossdesk.android.ui.session

import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.nativeKeyCode
import androidx.compose.ui.input.key.onKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import com.crossdesk.android.viewer.KeyMap
import com.crossdesk.android.viewer.SpecialKeys
import com.crossdesk.android.viewer.Typing
import uniffi.crossdesk_ffi.FfiInputEvent

/**
 * Keeps one space in the field: phone keyboards send nothing for Backspace in an empty field.
 * Deleting it means Backspace; anything added is typed on the remote computer.
 */
private const val SENTINEL = " "

private fun sentinelValue() = TextFieldValue(SENTINEL, TextRange(SENTINEL.length))

/** An invisible text field: it opens the soft keyboard and forwards what is typed. */
@Composable
fun KeyboardCatcher(
    keys: SpecialKeys,
    send: (FfiInputEvent) -> Unit,
) {
    val focus = remember { FocusRequester() }
    val keyboard = LocalSoftwareKeyboardController.current
    val typing = remember(keys) { Typing(keys, send) }
    var value by remember { mutableStateOf(sentinelValue()) }
    BasicTextField(
        value = value,
        onValueChange = { changed ->
            val text = changed.text
            if (text.startsWith(SENTINEL)) typing.type(text.removePrefix(SENTINEL)) else typing.backspace()
            value = sentinelValue()
        },
        modifier =
            Modifier.size(1.dp).focusRequester(focus).onKeyEvent { event ->
                // Hardware keyboards: keys that are not text go as key presses.
                val evdev = KeyMap.toEvdev(event.key.nativeKeyCode) ?: return@onKeyEvent false
                if (KeyMap.isText(event.key.nativeKeyCode)) return@onKeyEvent false
                typing.move(evdev, isDown = event.type == KeyEventType.KeyDown)
                true
            },
    )
    LaunchedEffect(Unit) {
        focus.requestFocus()
        keyboard?.show()
    }
    // In another app, or without this field, nobody hears any more that a key goes up.
    val isHeard = LocalWindowInfo.current.isWindowFocused
    DisposableEffect(typing, isHeard) { onDispose { typing.letGo() } }
}
