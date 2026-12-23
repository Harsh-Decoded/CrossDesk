package com.crossdesk.android.ui.parts

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import uniffi.crossdesk_ffi.ArgbColor

/** A field for a password. It never shows it, and the keyboard does not learn it. */
@Composable
fun PasswordField(
    label: String,
    text: String,
    onType: (String) -> Unit,
    ground: ArgbColor,
    modifier: Modifier = Modifier,
    imeAction: ImeAction = ImeAction.Done,
    onDone: () -> Unit = {},
) {
    val look = LocalLook.current
    BasicTextField(
        value = text,
        onValueChange = onType,
        modifier = modifier.semantics { contentDescription = label },
        textStyle = look.text.body.copy(color = look.roles.ink.color),
        singleLine = true,
        cursorBrush = SolidColor(look.roles.ink.color),
        visualTransformation = PasswordVisualTransformation(),
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = imeAction),
        keyboardActions = KeyboardActions(onDone = { onDone() }),
        decorationBox = { field ->
            Box(
                modifier =
                    Modifier
                        .fillMaxWidth()
                        .clip(look.round)
                        .background(ground.color)
                        .heightIn(min = TALL)
                        .padding(horizontal = 16.dp, vertical = 6.dp),
                contentAlignment = Alignment.CenterStart,
            ) { field() }
        },
    )
}

/** The words above a field. The field itself has them for a screen reader. */
@Composable
fun Labelled(
    label: String,
    modifier: Modifier = Modifier,
    color: ArgbColor = LocalLook.current.roles.ink,
    field: @Composable () -> Unit,
) {
    Column(modifier = modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Text(label, modifier = Modifier.clearAndSetSemantics { }, color = color.color)
        field()
    }
}
