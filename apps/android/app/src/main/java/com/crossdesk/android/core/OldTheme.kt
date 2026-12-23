package com.crossdesk.android.core

import android.content.Context
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FfiException
import uniffi.crossdesk_ffi.Theme

/** Where CrossDesk 1.3.2 and earlier kept the theme. Now it is one of the settings of the core. */
private const val KEY = "theme"

fun takeOverOldTheme(
    context: Context,
    core: CrossDeskCore,
) {
    val preferences = phonePreferences(context)
    takeOverOldTheme(preferences.getString(KEY, null), core) { preferences.edit().remove(KEY).apply() }
}

/** Moves the theme of an earlier version into the settings, once. [old] is what that version called it. */
fun takeOverOldTheme(
    old: String?,
    core: CrossDeskCore,
    forget: () -> Unit,
) {
    if (old == null) return
    val theme = Theme.entries.firstOrNull { it.name == old } ?: Theme.SYSTEM
    // A theme that was chosen in this version counts more.
    val isNewer = core.overview(emptyList()).settings.theme != Theme.SYSTEM
    try {
        if (theme != Theme.SYSTEM && !isNewer) core.useTheme(theme)
    } catch (_: FfiException) {
        // The old theme is still there, so the next start tries again.
        return
    }
    forget()
}
