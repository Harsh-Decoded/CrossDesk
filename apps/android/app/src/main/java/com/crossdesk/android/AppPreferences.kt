package com.crossdesk.android

import android.content.Context
import com.crossdesk.android.ui.ThemeChoice
import com.crossdesk.android.viewer.InputMode

/** Small choices remembered between launches. Nothing secret is stored here. */
class AppPreferences(
    context: Context,
) {
    private val prefs = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    var inputMode: InputMode
        get() = enumOrDefault(prefs.getString(KEY_INPUT_MODE, null), InputMode.MOUSE)
        set(value) = prefs.edit().putString(KEY_INPUT_MODE, value.name).apply()

    var theme: ThemeChoice
        get() = enumOrDefault(prefs.getString(KEY_THEME, null), ThemeChoice.SYSTEM)
        set(value) = prefs.edit().putString(KEY_THEME, value.name).apply()

    private inline fun <reified T : Enum<T>> enumOrDefault(
        name: String?,
        default: T,
    ): T = enumValues<T>().firstOrNull { it.name == name } ?: default

    private companion object {
        const val FILE = "crossdesk_preferences"
        const val KEY_INPUT_MODE = "input_mode"
        const val KEY_THEME = "theme"
    }
}
