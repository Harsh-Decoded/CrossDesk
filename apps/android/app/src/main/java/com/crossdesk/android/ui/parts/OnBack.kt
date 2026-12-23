package com.crossdesk.android.ui.parts

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable

/** What "Back" of the phone does. While a sheet is open, it is about the sheet alone. */
@Composable
fun OnBack(
    isEnabled: Boolean = true,
    action: () -> Unit,
) {
    BackHandler(enabled = isEnabled && !LocalIsBehindASheet.current, onBack = action)
}
