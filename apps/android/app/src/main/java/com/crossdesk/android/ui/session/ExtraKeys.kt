package com.crossdesk.android.ui.session

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.parts.LOW
import com.crossdesk.android.ui.parts.TALL
import com.crossdesk.android.viewer.KeyMap
import com.crossdesk.android.viewer.ModifierKey
import com.crossdesk.android.viewer.SpecialKeys

/** Keys that the keyboard of a phone does not have. Ctrl, Alt, Shift and Win stay down until the next key. */
@Composable
fun ExtraKeys(
    keys: SpecialKeys,
    modifier: Modifier = Modifier,
) {
    val held by keys.held.collectAsState()
    Row(
        modifier =
            modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(start = 12.dp, top = 8.dp, end = 12.dp, bottom = 2.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        ModifierKey.entries.forEach { key ->
            val isHeld = key in held
            Key(key.label, isHeld, Modifier.toggleable(isHeld, role = Role.Switch) { keys.toggle(key) })
        }
        KeyMap.extraKeys.forEach { key ->
            Key(key.label, isHeld = false, Modifier.clickable(role = Role.Button) { keys.press(key.evdev) })
        }
    }
}

@Composable
private fun Key(
    label: String,
    isHeld: Boolean,
    action: Modifier,
) {
    val look = LocalLook.current
    val frame = look.roles.frame
    Box(
        modifier =
            Modifier
                .clip(look.round)
                .background((if (isHeld) frame.main else frame.picked).color)
                .then(action)
                .defaultMinSize(minWidth = TALL, minHeight = LOW)
                .padding(horizontal = 12.dp, vertical = 4.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = (if (isHeld) frame.onMain else frame.ink).color)
    }
}
