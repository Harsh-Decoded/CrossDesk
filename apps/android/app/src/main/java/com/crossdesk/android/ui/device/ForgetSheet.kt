package com.crossdesk.android.ui.device

import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.Problem
import com.crossdesk.android.ui.parts.Sheet
import com.crossdesk.android.ui.parts.SheetTitle
import com.crossdesk.android.ui.parts.TwoButtons

private const val WHAT_IT_MEANS = "It leaves your saved devices. To connect again you need its ID or address."

/** Asks before a saved device is forgotten. */
@Composable
fun ForgetSheet(
    name: String,
    problem: String?,
    onCancel: () -> Unit,
    onForget: () -> Unit,
) {
    Sheet("Forget this device") {
        SheetTitle("Forget $name?", WHAT_IT_MEANS)
        if (problem != null) Problem(problem)
        TwoButtons {
            AppButton("Cancel", onCancel, Modifier.weight(1f))
            AppButton("Forget", onForget, Modifier.weight(1f), ButtonKind.REMOVE)
        }
    }
}
