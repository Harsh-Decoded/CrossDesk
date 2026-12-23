package com.crossdesk.android.host

import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow

/**
 * "Share the sound". Android has to allow it first. It has no permission for the sound alone: its question is
 * about the microphone, which this app never uses. [turn] switches the sharing on or off in the core.
 */
class SoundSharing(
    private val isAllowed: () -> Boolean,
    private val isOn: () -> Boolean,
    private val turn: (Boolean) -> Unit,
) {
    private val _isRefused = MutableStateFlow(false)

    /** The person wanted to share the sound, but Android does not allow it. */
    val isRefused: StateFlow<Boolean> = _isRefused.asStateFlow()

    private val _questions = Channel<Unit>(Channel.CONFLATED)

    /** Each time, Android has to ask its question. */
    val questions: Flow<Unit> = _questions.receiveAsFlow()

    fun share(on: Boolean) {
        _isRefused.value = false
        if (on && !isAllowed()) _questions.trySend(Unit) else turn(on)
    }

    /** Android's answer. */
    fun answered(isYes: Boolean) {
        _isRefused.value = !isYes
        if (isYes) turn(true)
    }

    /**
     * Android's settings can take the permission back, and "Only this time" ends by itself. Android does not say
     * so, and the app looks each time it comes to the front.
     */
    fun lookAgain() {
        val isAllowed = isAllowed()
        if (_isRefused.value && isAllowed) {
            answered(isYes = true)
        } else if (isOn() && !isAllowed) {
            _isRefused.value = true
            turn(false)
        }
    }
}
