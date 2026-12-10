package com.crossdesk.android.ui.session

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.crossdesk.android.ui.CrossDeskColors
import com.crossdesk.android.viewer.KeyMap
import com.crossdesk.android.viewer.ModifierKey
import com.crossdesk.android.viewer.SpecialKeys

/** Keys a phone keyboard lacks: Ctrl, Alt, Shift, Win (tap to hold), Esc, Tab, arrows, F1–F12... */
@Composable
fun ExtraKeysBar(
    keys: SpecialKeys,
    held: Set<ModifierKey>,
) {
    val colors =
        FilterChipDefaults.filterChipColors(
            labelColor = CrossDeskColors.OnToolbar,
            selectedContainerColor = CrossDeskColors.Live,
            selectedLabelColor = CrossDeskColors.OnLive,
        )
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).padding(horizontal = 8.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        ModifierKey.entries.forEach { modifier ->
            FilterChip(
                selected = modifier in held,
                onClick = { keys.toggle(modifier) },
                label = { Text(modifier.label) },
                colors = colors,
            )
        }
        KeyMap.extraKeys.forEach { key ->
            FilterChip(
                selected = false,
                onClick = { keys.press(key.evdev) },
                label = { Text(key.label) },
                colors = colors,
            )
        }
    }
}
