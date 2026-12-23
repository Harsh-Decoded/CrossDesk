package com.crossdesk.android.ui.people

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.LocalRowGround
import com.crossdesk.android.ui.parts.Sheet
import com.crossdesk.android.ui.parts.SheetTitle
import com.crossdesk.android.ui.parts.TwoButtons
import uniffi.crossdesk_ffi.People
import uniffi.crossdesk_ffi.Person

private const val TITLE = "Connected to this phone"

/** Who is connected, during a session with another device. */
@Composable
fun PeopleSheet(
    people: People,
    onEnd: (Person) -> Unit,
    onEndAll: () -> Unit,
    onClose: () -> Unit,
) {
    Sheet(TITLE) {
        SheetTitle(TITLE)
        CompositionLocalProvider(LocalRowGround provides LocalLook.current.roles.sheet) {
            Column {
                people.persons.forEach { PersonRow(it, { onEnd(it) }, PaddingValues(vertical = 6.dp)) }
            }
        }
        TwoButtons {
            AppButton("Close", onClose, Modifier.weight(1f))
            AppButton("End all", onEndAll, Modifier.weight(1f))
        }
    }
}
