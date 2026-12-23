package com.crossdesk.android.viewer

import android.content.Context
import com.crossdesk.android.core.phonePreferences

private const val KEY = "input_mode"

/** The choice as it was kept on this phone. It is about touching, so the core does not know it. */
fun savedInputMode(context: Context): InputModeChoice {
    val preferences = phonePreferences(context)
    val saved = preferences.getString(KEY, null)
    val first = InputMode.entries.firstOrNull { it.name == saved } ?: InputMode.MOUSE
    return InputModeChoice(first) { mode -> preferences.edit().putString(KEY, mode.name).apply() }
}
