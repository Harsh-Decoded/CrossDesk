package com.crossdesk.android.ui

import com.crossdesk.android.RunningApp
import com.crossdesk.android.core.Tasks
import com.crossdesk.android.host.NoticeCheck
import com.crossdesk.android.host.SoundSharing
import com.crossdesk.android.viewer.InputModeChoice
import com.crossdesk.android.viewer.SessionModel
import kotlinx.coroutines.flow.StateFlow

/** Everything the pages show, and everything they can do. */
class AppModels(
    app: RunningApp,
    /** Others can tap and type here: the accessibility service of the app is on. */
    val canBeControlled: StateFlow<Boolean>,
    val notices: NoticeCheck,
    val soundSharing: SoundSharing,
    val inputModes: InputModeChoice,
    val sessions: SessionModel,
    val tasks: Tasks,
    val version: String,
) {
    val core = app.core
    val brand = app.brand
    val overviews = app.overviews
    val access = app.access
    val visiblePages = app.visiblePages
    val navigation = Navigation(core, brand.words, sessions::connect)
}
