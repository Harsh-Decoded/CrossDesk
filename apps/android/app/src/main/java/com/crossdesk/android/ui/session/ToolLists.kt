package com.crossdesk.android.ui.session

import com.crossdesk.android.look.AppIcon
import com.crossdesk.android.viewer.LiveSession
import com.crossdesk.android.viewer.RemoteViewState
import com.crossdesk.android.viewer.SessionTools

private val PHONE_BUTTON_ICONS =
    mapOf(
        "back" to AppIcon.BACK,
        "home" to AppIcon.HOME,
        "recent" to AppIcon.RECENT,
    )

/** The buttons that a phone has below its screen. A computer has none, and who only watches gets none. */
fun phoneButtons(
    live: LiveSession,
    state: SessionTools,
): List<Tool> {
    if (!state.rights.control) return emptyList()
    return live.remote.buttons.map { button ->
        Tool(button.label, PHONE_BUTTON_ICONS[button.id] ?: AppIcon.HOME) { live.press(button) }
    }
}

/** The tools that fit what the other device is, and what may be done there. */
fun tools(
    live: LiveSession,
    state: SessionTools,
    view: RemoteViewState,
    onKeyboard: () -> Unit,
    onMore: () -> Unit,
): List<Tool> =
    buildList {
        val controlsAComputer = state.rights.control && !live.remote.isPhone
        if (controlsAComputer) add(Tool(view.mode.label, AppIcon.MOUSE, onClick = live::swapMode))
        if (state.rights.control) add(Tool("Keyboard", AppIcon.KEYBOARD, onClick = onKeyboard))
        if (controlsAComputer) add(Tool("Keys", AppIcon.SPECIAL, isOn = state.showsKeys, onClick = live::flipKeys))
        if (view.viewport.isFitted) {
            add(Tool("Zoom in", AppIcon.FULL) { live.input.zoom(isIn = true) })
        } else {
            add(Tool("Fit", AppIcon.SMALL) { live.input.zoom(isIn = false) })
        }
        add(Tool("More", AppIcon.MORE, onClick = onMore))
    }
