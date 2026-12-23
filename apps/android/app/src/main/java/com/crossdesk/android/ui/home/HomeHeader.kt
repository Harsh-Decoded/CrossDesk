package com.crossdesk.android.ui.home

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.CompanyLogo
import com.crossdesk.android.look.ICON_IN_A_BUTTON
import com.crossdesk.android.look.Icon
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.InFrame
import com.crossdesk.android.ui.parts.LOW
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.PictureButton

private const val CONNECT_TO = "Connect to name, ID or address"
private val LOGO_HEIGHT = 26.dp
private val WIDEST_LOGO = 230.dp

/** The company, the way to the settings, and the field to connect. */
@Composable
fun HomeHeader(
    search: DeviceSearch,
    actions: SearchActions,
    onSettings: () -> Unit,
) {
    val room = LocalRoom.current
    InFrame {
        Column(Modifier.padding(room.sides(top = room.top, bottom = 12.dp))) {
            Row(
                modifier = Modifier.padding(start = 16.dp, bottom = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Company(Modifier.weight(1f))
                PictureButton("Settings", onSettings) { Icon(AppIcon.SLIDERS, ICON_IN_A_BUTTON) }
            }
            if (LocalLook.current.brand.look.canConnect) SearchField(search, actions)
        }
    }
}

/** The logo and the name of the company. A wide logo already has the name in it. */
@Composable
fun Company(modifier: Modifier = Modifier) {
    val look = LocalLook.current
    val company = look.brand.look.company
    val logo = look.brand.look.logo
    val shape = logo?.let { (it.width / it.height).toFloat() }
    if (logo != null && shape != null && logo.isWide) {
        Box(modifier.semantics { heading() }) {
            CompanyLogo(
                Modifier
                    .widthIn(max = WIDEST_LOGO)
                    .height(LOGO_HEIGHT)
                    .aspectRatio(shape)
                    .semantics { contentDescription = company },
            )
        }
        return
    }
    Row(
        modifier = modifier,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (shape != null) CompanyLogo(Modifier.height(LOGO_HEIGHT).aspectRatio(shape))
        Text(
            text = company,
            modifier = Modifier.semantics { heading() },
            style = look.text.company,
            maxLines = 2,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Typing filters the list, and "Connect" goes to what was typed. */
@Composable
private fun SearchField(
    search: DeviceSearch,
    actions: SearchActions,
) {
    val look = LocalLook.current
    val frame = look.roles.frame
    Row(
        modifier =
            Modifier
                .fillMaxWidth()
                .clip(look.round)
                .background(frame.field.color)
                .heightIn(min = 52.dp)
                .padding(start = 16.dp, end = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(AppIcon.SEARCH, 21.dp, tint = frame.fieldMuted.color)
        BasicTextField(
            value = search.text,
            onValueChange = actions.onType,
            modifier = Modifier.weight(1f).semantics { contentDescription = CONNECT_TO },
            textStyle = look.text.body.copy(color = frame.fieldInk.color),
            singleLine = true,
            cursorBrush = SolidColor(frame.fieldInk.color),
            keyboardOptions =
                KeyboardOptions(
                    capitalization = KeyboardCapitalization.None,
                    autoCorrectEnabled = false,
                    imeAction = ImeAction.Go,
                ),
            keyboardActions = KeyboardActions(onGo = { if (search.isTyped) actions.onConnect() }),
            decorationBox = { field ->
                Box(contentAlignment = Alignment.CenterStart) {
                    if (search.text.isEmpty()) {
                        Text(CONNECT_TO, color = frame.fieldMuted.color, maxLines = 1, overflow = TextOverflow.Ellipsis)
                    }
                    field()
                }
            },
        )
        if (search.isTyped) AppButton("Connect", actions.onConnect, kind = ButtonKind.MAIN, height = LOW)
    }
}
