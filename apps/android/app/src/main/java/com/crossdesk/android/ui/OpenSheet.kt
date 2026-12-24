package com.crossdesk.android.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.crossdesk.android.core.Subject
import com.crossdesk.android.core.about
import com.crossdesk.android.ui.access.PasswordSheet
import com.crossdesk.android.ui.device.ForgetSheet
import com.crossdesk.android.ui.parts.OnBack
import com.crossdesk.android.ui.people.PeopleSheet
import com.crossdesk.android.ui.session.MoreSheet
import com.crossdesk.android.viewer.LiveSession
import com.crossdesk.android.viewer.SessionView
import uniffi.crossdesk_ffi.Overview

/** The sheets that a person opens. The question of someone who wants to connect comes by itself. */
sealed interface OpenSheet {
    data object Password : OpenSheet

    data class Forget(
        val deviceId: String,
        val name: String,
    ) : OpenSheet

    /** Who is connected to this phone, during a session with another device. */
    data object People : OpenSheet

    /** More tools of the session. */
    data object More : OpenSheet
}

/** The session can end, and the people can leave, while their sheet is open. */
fun OpenSheet.fits(
    overview: Overview,
    view: SessionView?,
): Boolean =
    when (this) {
        OpenSheet.Password, is OpenSheet.Forget -> true
        OpenSheet.People -> view is SessionView.Live && overview.people.persons.isNotEmpty()
        OpenSheet.More -> view is SessionView.Live
    }

@Composable
fun SheetContent(
    sheet: OpenSheet,
    app: AppModels,
    overview: Overview,
    view: SessionView?,
    close: () -> Unit,
) {
    when (sheet) {
        OpenSheet.Password -> {
            OnBack(action = app.access::cancelPassword)
            PasswordSheet(
                sharesSound = overview.settings.shareSound,
                canHear = overview.access.passwordRights.hear,
                onCancel = app.access::cancelPassword,
                onSave = app.access::savePassword,
            )
        }
        is OpenSheet.Forget -> Forget(sheet, app, close)
        OpenSheet.People -> {
            val actions = peopleActions(app)
            OnBack(action = close)
            PeopleSheet(overview.people, actions.onEnd, actions.onEndAll, close)
        }
        OpenSheet.More -> {
            OnBack(action = close)
            if (view is SessionView.Live) MoreSheet(view.session, chooseFilesFor(view.session), close)
        }
    }
}

/** While files cannot be pasted, the list of files stays closed. The picture shows a line that says why. */
@Composable
private fun chooseFilesFor(live: LiveSession): () -> Unit {
    val phone = LocalPhone.current
    return { if (live.files.canChoose()) phone.chooseFiles(live.remote.name) }
}

@Composable
private fun Forget(
    sheet: OpenSheet.Forget,
    app: AppModels,
    close: () -> Unit,
) {
    val problem by app.tasks.problem.collectAsState()
    val cancel = {
        app.tasks.forgetProblem()
        close()
    }
    val leave = {
        close()
        app.sessions.close()
        app.navigation.open(Place.Home)
    }
    OnBack(action = cancel)
    ForgetSheet(
        name = sheet.name,
        problem = problem.about(Subject.FORGET),
        onCancel = cancel,
        onForget = { app.tasks.start(Subject.FORGET, then = leave) { app.core.forget(sheet.deviceId) } },
    )
}
