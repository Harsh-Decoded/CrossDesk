package com.crossdesk.android.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.Icon
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color

/** A button that opens a list to choose from. [name] says what is chosen. */
@Composable
fun <Id> DropDown(
    name: String,
    chosen: Id,
    choices: List<Pair<Id, String>>,
    onPick: (Id) -> Unit,
    modifier: Modifier = Modifier,
) {
    val look = LocalLook.current
    val chosenLabel = choices.firstOrNull { (id, _) -> id == chosen }?.second.orEmpty()
    var isOpen by remember { mutableStateOf(false) }
    Box(modifier) {
        Box(
            modifier =
                Modifier
                    .clip(look.round)
                    .background(look.roles.button.color)
                    .clickable(role = Role.DropdownList) { isOpen = true }
                    .heightIn(min = LOW)
                    .semantics {
                        contentDescription = name
                        stateDescription = chosenLabel
                    },
            contentAlignment = Alignment.CenterStart,
        ) {
            Text(
                text = chosenLabel,
                modifier = Modifier.padding(start = 14.dp, top = 4.dp, end = 34.dp, bottom = 4.dp),
            )
            Icon(AppIcon.DOWN, 14.dp, Modifier.align(Alignment.CenterEnd).padding(end = 10.dp))
        }
        DropdownMenu(expanded = isOpen, onDismissRequest = { isOpen = false }) {
            choices.forEach { (id, label) ->
                DropdownMenuItem(
                    text = { Text(label, style = if (id == chosen) look.text.strong else look.text.body) },
                    onClick = {
                        isOpen = false
                        onPick(id)
                    },
                )
            }
        }
    }
}
