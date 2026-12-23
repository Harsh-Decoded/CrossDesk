package com.crossdesk.android.ui.access

import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.Labelled
import com.crossdesk.android.ui.parts.PasswordField
import com.crossdesk.android.ui.parts.Problem
import com.crossdesk.android.ui.parts.Sheet
import com.crossdesk.android.ui.parts.SheetTitle
import com.crossdesk.android.ui.parts.TwoButtons

private const val TITLE = "Password for this phone"
private const val WHAT_IT_MEANS = "Anyone who has it can connect without being allowed. At least 8 characters."

/** Asks for a new password. [onSave] says what is wrong with it, or nothing. */
@Composable
fun PasswordSheet(
    onCancel: () -> Unit,
    onSave: (password: String, repeated: String) -> String?,
) {
    // Not "saveable": a password must not get into the state that Android keeps for the app.
    var password by remember { mutableStateOf("") }
    var repeated by remember { mutableStateOf("") }
    var problem by remember { mutableStateOf<String?>(null) }
    val save = { problem = onSave(password, repeated) }
    val ground = LocalLook.current.roles.group

    Sheet(TITLE) {
        SheetTitle(TITLE, WHAT_IT_MEANS)
        Labelled("New password") {
            PasswordField(
                label = "New password",
                text = password,
                onType = {
                    password = it
                    problem = null
                },
                ground = ground,
                imeAction = ImeAction.Next,
            )
        }
        Labelled("The same again") {
            PasswordField(
                label = "The same again",
                text = repeated,
                onType = {
                    repeated = it
                    problem = null
                },
                ground = ground,
                onDone = save,
            )
        }
        problem?.let { Problem(it) }
        TwoButtons {
            AppButton("Cancel", onCancel, Modifier.weight(1f))
            AppButton("Save", save, Modifier.weight(1f), ButtonKind.MAIN)
        }
    }
}
