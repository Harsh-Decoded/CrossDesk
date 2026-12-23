package com.crossdesk.android.ui.home

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.DevicePicture
import com.crossdesk.android.look.Lamp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.ui.parts.CopyButton
import com.crossdesk.android.ui.parts.Hint
import com.crossdesk.android.ui.parts.LinkRow
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.Rows
import uniffi.crossdesk_ffi.Access
import uniffi.crossdesk_ffi.ThisDevice

/** The ID is of no use to others while nobody can connect. */
private const val FAINT = 0.45f

/** Where the ID may be broken into lines, in very large text: after a group, not inside one. */
private const val GROUP_END = "-\u200B"

/** The ID of this phone, and who can connect to it. */
@Composable
fun ThisPhone(
    here: ThisDevice,
    access: Access,
    onAccess: () -> Unit,
) {
    val look = LocalLook.current
    Rows {
        ListRow(
            height = 68.dp,
            padding = PaddingValues(horizontal = 16.dp, vertical = 10.dp),
            end = { CopyButton(here.id) },
        ) {
            DevicePicture(here.platform, Lamp.LIT, 34.dp)
            Column(Modifier.weight(1f)) {
                Hint("This phone’s ID")
                Text(
                    text = here.id.replace("-", GROUP_END),
                    modifier = Modifier.alpha(if (access == Access.NOBODY) FAINT else 1f),
                    style = look.text.ownId,
                )
            }
        }
        val choice =
            look.brand.words.access
                .firstOrNull { it.access == access }
        LinkRow("Who can connect", onAccess, value = choice?.shortLabel)
    }
}
