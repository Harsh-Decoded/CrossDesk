package com.crossdesk.android.viewer

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.crossdesk_ffi.FfiInputEvent

/**
 * Sends keys the phone keyboard lacks. Modifiers are "sticky": tap Ctrl, then C,
 * and the remote computer gets Ctrl+C. They let go after that one key.
 */
class SpecialKeys(
    private val send: (FfiInputEvent) -> Unit,
) {
    private val _held = MutableStateFlow<Set<ModifierKey>>(emptySet())
    val held: StateFlow<Set<ModifierKey>> = _held.asStateFlow()

    val hasHeldModifiers: Boolean
        get() = _held.value.isNotEmpty()

    fun toggle(modifier: ModifierKey) {
        val current = _held.value
        _held.value = if (modifier in current) current - modifier else current + modifier
    }

    /** Presses one key together with the held modifiers, then releases everything. */
    fun press(evdev: Int) {
        val combo = _held.value.map { it.evdev } + evdev
        letGo()
        combo.forEach { send(FfiInputEvent.Key(it.toUInt(), true)) }
        combo.asReversed().forEach { send(FfiInputEvent.Key(it.toUInt(), false)) }
    }

    /** Nobody sees any more that they are held. */
    fun letGo() {
        _held.value = emptySet()
    }
}
