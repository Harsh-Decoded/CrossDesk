package com.crossdesk.android.ui.people

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.BOLDER
import com.crossdesk.android.look.CountPicture
import com.crossdesk.android.look.DevicePicture
import com.crossdesk.android.look.ICON_IN_A_BUTTON
import com.crossdesk.android.look.Icon
import com.crossdesk.android.look.Lamp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.LOW
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.RowWords
import com.crossdesk.android.ui.parts.TALL
import com.crossdesk.android.ui.parts.unreachableBehindASheet
import uniffi.crossdesk_ffi.People
import uniffi.crossdesk_ffi.Person

private const val HIGHEST = 0.7f
private const val HALF_TURN = 180f
private val PICTURE = 36.dp
private val ROW_PADDING = PaddingValues(start = 28.dp, top = 6.dp, end = 16.dp, bottom = 6.dp)

/** Opens the page of a person, or ends sessions. */
class PeopleActions(
    val onOpen: (Person) -> Unit,
    val onEnd: (Person) -> Unit,
    val onEndAll: () -> Unit,
)

/** Who is connected, at the bottom of every page. With several people it opens to a list. */
@Composable
fun ConnectedLine(
    people: People,
    actions: PeopleActions,
) {
    val room = LocalRoom.current
    val areSeveral = people.persons.size > 1
    var isOpen by rememberSaveable { mutableStateOf(false) }
    Column(
        modifier =
            Modifier
                .fillMaxWidth()
                .background(LocalLook.current.roles.card.color)
                .heightIn(max = room.height * HIGHEST)
                .verticalScroll(rememberScrollState())
                .unreachableBehindASheet()
                .semantics { liveRegion = LiveRegionMode.Polite }
                .padding(room.sides(top = 6.dp, bottom = room.bottom(14.dp), least = 0.dp, widest = 624.dp)),
    ) {
        if (areSeveral) Summary(people, isOpen, onFlip = { isOpen = !isOpen }, onEndAll = actions.onEndAll)
        if (!areSeveral || isOpen) {
            people.persons.forEach { PersonRow(it, onEnd = { actions.onEnd(it) }, onOpen = { actions.onOpen(it) }) }
        }
    }
}

@Composable
private fun Summary(
    people: People,
    isOpen: Boolean,
    onFlip: () -> Unit,
    onEndAll: () -> Unit,
) {
    ListRow(padding = ROW_PADDING, end = { AppButton("End all", onEndAll, height = LOW) }) {
        Who(
            onClick = onFlip,
            modifier = Modifier.semantics { stateDescription = if (isOpen) "Expanded" else "Collapsed" },
        ) {
            CountPicture(people.persons.size, PICTURE)
            RowWords(people.title, people.summary)
            Icon(
                icon = AppIcon.UP,
                size = ICON_IN_A_BUTTON,
                modifier = Modifier.rotate(if (isOpen) HALF_TURN else 0f),
                tint = LocalLook.current.roles.muted.color,
                stroke = BOLDER,
            )
        }
    }
}

/** One person, with the button that ends the session. */
@Composable
fun PersonRow(
    person: Person,
    onEnd: () -> Unit,
    padding: PaddingValues = ROW_PADDING,
    onOpen: (() -> Unit)? = null,
) {
    ListRow(
        padding = padding,
        end = { AppButton("End", onEnd, Modifier.widthIn(min = 64.dp), height = LOW, label = person.endLabel) },
    ) {
        Who(onOpen) {
            DevicePicture(person.platform, Lamp.LIVE, PICTURE)
            RowWords(person.name, person.summary)
        }
    }
}

/** The part of a row that says who it is. It opens something, if there is something to open. */
@Composable
private fun RowScope.Who(
    onClick: (() -> Unit)?,
    modifier: Modifier = Modifier,
    content: @Composable RowScope.() -> Unit,
) {
    Row(
        modifier =
            modifier
                .weight(1f)
                .then(if (onClick == null) Modifier else Modifier.clickable(role = Role.Button, onClick = onClick))
                .heightIn(min = TALL),
        horizontalArrangement = Arrangement.spacedBy(14.dp),
        verticalAlignment = Alignment.CenterVertically,
        content = content,
    )
}
