package com.crossdesk.android.core

/** Does [action] with a codec. If it was stopped a moment ago, nothing happens, and that is fine. */
inline fun unlessStopped(action: () -> Unit) {
    try {
        action()
    } catch (_: IllegalStateException) {
        return
    }
}
