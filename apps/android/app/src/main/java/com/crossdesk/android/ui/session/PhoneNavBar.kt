package com.crossdesk.android.ui.session

import androidx.annotation.DrawableRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import com.crossdesk.android.R
import com.crossdesk.android.ui.CrossDeskColors
import com.crossdesk.android.viewer.KeyMap
import com.crossdesk.android.viewer.Shortcut

private val BUTTONS =
    listOf(
        R.drawable.ic_back to KeyMap.phoneBack,
        R.drawable.ic_phone_home to KeyMap.phoneHome,
        R.drawable.ic_recent_apps to KeyMap.phoneRecentApps,
    )

/** Back, Home and Recent apps of the remote phone, where its own navigation bar would be. */
@Composable
fun PhoneNavBar(onPress: (Shortcut) -> Unit) {
    Row(
        modifier = Modifier.fillMaxWidth().background(CrossDeskColors.Toolbar),
        horizontalArrangement = Arrangement.SpaceEvenly,
    ) {
        BUTTONS.forEach { (icon, button) -> NavButton(icon, button, onPress) }
    }
}

@Composable
private fun NavButton(
    @DrawableRes icon: Int,
    button: Shortcut,
    onPress: (Shortcut) -> Unit,
) {
    IconButton(onClick = { onPress(button) }) {
        Icon(painterResource(icon), contentDescription = button.label, tint = CrossDeskColors.OnToolbar)
    }
}
