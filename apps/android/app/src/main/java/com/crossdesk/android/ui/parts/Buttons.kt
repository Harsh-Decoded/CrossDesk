package com.crossdesk.android.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.BOLDER
import com.crossdesk.android.look.ICON_IN_A_BUTTON
import com.crossdesk.android.look.Icon
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import uniffi.crossdesk_ffi.ArgbColor
import uniffi.crossdesk_ffi.Roles

enum class ButtonKind {
    /** The one strong button. */
    MAIN,

    /** A quiet one on a card or a sheet. */
    PLAIN,

    /** A quiet one on the page itself. */
    PAGE,

    /** Removes something, on the page itself. */
    DANGER,

    /** Removes something, in a sheet. */
    REMOVE,

    /** Only words, at the end of a row. */
    TEXT,

    /** The strong one in the frame. */
    FRAME,
}

/** The heights of a button: by itself, and inside a row. */
val TALL = 48.dp
val LOW = 44.dp

private val TALL_PADDING = PaddingValues(horizontal = 18.dp, vertical = 8.dp)
private val LOW_PADDING = PaddingValues(horizontal = 16.dp, vertical = 6.dp)
private val TEXT_PADDING = PaddingValues(horizontal = 4.dp, vertical = 8.dp)

/** [label] is what a screen reader says, when the text alone is not enough. */
@Composable
fun AppButton(
    text: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    kind: ButtonKind = ButtonKind.PLAIN,
    height: Dp = TALL,
    label: String? = null,
) {
    val look = LocalLook.current
    val isStrong = kind == ButtonKind.MAIN || kind == ButtonKind.TEXT || kind == ButtonKind.FRAME
    val padding =
        when {
            kind == ButtonKind.TEXT -> TEXT_PADDING
            height == TALL -> TALL_PADDING
            else -> LOW_PADDING
        }
    Box(
        modifier =
            modifier
                .clip(look.round)
                .then(buttonGround(look.roles, kind))
                .clickable(role = Role.Button, onClick = onClick)
                .defaultMinSize(minHeight = height)
                .padding(padding),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            modifier = if (label == null) Modifier else Modifier.clearAndSetSemantics { contentDescription = label },
            color = buttonInk(look.roles, kind).color,
            style = if (isStrong) look.text.strong else look.text.body,
            textAlign = TextAlign.Center,
        )
    }
}

private fun buttonGround(
    roles: Roles,
    kind: ButtonKind,
): Modifier {
    val color: ArgbColor =
        when (kind) {
            ButtonKind.MAIN -> roles.fill
            ButtonKind.PLAIN, ButtonKind.REMOVE -> roles.button
            ButtonKind.PAGE, ButtonKind.DANGER -> roles.card
            ButtonKind.FRAME -> roles.frame.main
            ButtonKind.TEXT -> return Modifier
        }
    return Modifier.background(color.color)
}

private fun buttonInk(
    roles: Roles,
    kind: ButtonKind,
): ArgbColor =
    when (kind) {
        ButtonKind.MAIN -> roles.onFill
        ButtonKind.PLAIN, ButtonKind.PAGE -> roles.ink
        ButtonKind.DANGER, ButtonKind.REMOVE -> roles.danger
        ButtonKind.FRAME -> roles.frame.onMain
        ButtonKind.TEXT -> roles.link
    }

/** Two buttons of the same size, so that neither looks like the right answer. */
@Composable
fun TwoButtons(content: @Composable RowScope.() -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(10.dp),
        content = content,
    )
}

/** A button that is only a picture, so [label] says what it does. */
@Composable
fun PictureButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    picture: @Composable () -> Unit,
) {
    Box(
        modifier =
            modifier
                .size(TALL)
                .clip(CircleShape)
                .clickable(role = Role.Button, onClick = onClick)
                .semantics { contentDescription = label },
        contentAlignment = Alignment.Center,
    ) { picture() }
}

@Composable
fun BackButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    PictureButton("Back", onClick, modifier) { Icon(AppIcon.LEFT, ICON_IN_A_BUTTON, stroke = BOLDER) }
}
