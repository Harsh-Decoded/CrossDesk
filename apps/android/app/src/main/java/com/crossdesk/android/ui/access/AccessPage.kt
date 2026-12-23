package com.crossdesk.android.ui.access

import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.crossdesk.android.host.needsPassword
import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.look.BOLDER
import com.crossdesk.android.look.DevicePicture
import com.crossdesk.android.look.ICON_IN_A_BUTTON
import com.crossdesk.android.look.Icon
import com.crossdesk.android.look.Lamp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.LocalPhone
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.LinkRow
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.Page
import com.crossdesk.android.ui.parts.Problem
import com.crossdesk.android.ui.parts.RadioRow
import com.crossdesk.android.ui.parts.RowWords
import com.crossdesk.android.ui.parts.Rows
import com.crossdesk.android.ui.parts.Section
import uniffi.crossdesk_ffi.Access
import uniffi.crossdesk_ffi.Device
import uniffi.crossdesk_ffi.Notice

/** What the page shows beside the list of trusted devices. */
data class AccessView(
    val choice: Access,
    val isRefused: Boolean,
    val problem: String?,
    /** Others can tap and type here: the accessibility service is on. */
    val canBeControlled: Boolean,
)

class AccessActions(
    val onChoose: (Access) -> Unit,
    val onChangePassword: () -> Unit,
    val onMakeAsk: (Device) -> Unit,
)

/** "Who can connect" */
@Composable
fun AccessPage(
    view: AccessView,
    trusted: List<Device>,
    trustedProblem: String?,
    actions: AccessActions,
    onBack: () -> Unit,
) {
    val brand = LocalLook.current.brand
    Page("Who can connect", onBack) {
        if (view.isRefused) Refused(brand.hints.refused)
        if (view.problem != null) Problem(view.problem)
        Rows(Modifier.selectableGroup()) {
            brand.words.access.forEach { choice ->
                RadioRow(choice.label, choice.detail, choice.access == view.choice, onPick = { actions.onChoose(choice.access) })
            }
        }
        if (view.choice.needsPassword) {
            Rows { LinkRow("Change the password", actions.onChangePassword, brand.hints.afterRestart) }
        }
        if (view.choice != Access.NOBODY && !view.canBeControlled) OnlyWatching(brand.hints.onlyWatching)
        Section("Let in without asking") {
            Trusted(trusted, actions.onMakeAsk)
            if (trustedProblem != null) Problem(trustedProblem)
        }
    }
}

/** Android asked whether the screen may be shared, and the answer was no. */
@Composable
private fun Refused(notice: Notice) {
    Rows(Modifier.semantics { liveRegion = LiveRegionMode.Assertive }) {
        ListRow {
            Icon(AppIcon.WARNING, ICON_IN_A_BUTTON, tint = LocalLook.current.roles.danger.color, stroke = BOLDER)
            RowWords(notice.title, notice.text)
        }
    }
}

/** Android lets others tap here only while the accessibility service of the app is on. */
@Composable
private fun OnlyWatching(notice: Notice) {
    val phone = LocalPhone.current
    Rows {
        ListRow { RowWords(notice.title, notice.text) }
        notice.action?.let { LinkRow(it, phone::openAccessibilitySettings) }
    }
}

@Composable
private fun Trusted(
    devices: List<Device>,
    onMakeAsk: (Device) -> Unit,
) {
    Rows {
        if (devices.isEmpty()) ListRow { RowWords("Everyone is asked", "No device gets in by itself.") }
        devices.forEach { device ->
            ListRow(end = { MakeItAsk(device, onMakeAsk) }) {
                DevicePicture(device.platform, if (device.near) Lamp.LIT else Lamp.DARK, 34.dp)
                RowWords(device.name, device.may)
            }
        }
    }
}

@Composable
private fun MakeItAsk(
    device: Device,
    onMakeAsk: (Device) -> Unit,
) = AppButton(
    text = "Make it ask",
    onClick = { onMakeAsk(device) },
    kind = ButtonKind.TEXT,
    label = "Make ${device.name} ask",
)
