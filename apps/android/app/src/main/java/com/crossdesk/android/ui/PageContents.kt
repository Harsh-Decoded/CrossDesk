package com.crossdesk.android.ui

import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import com.crossdesk.android.core.Subject
import com.crossdesk.android.core.about
import com.crossdesk.android.ui.access.AccessActions
import com.crossdesk.android.ui.access.AccessPage
import com.crossdesk.android.ui.access.AccessView
import com.crossdesk.android.ui.activity.ActivityPage
import com.crossdesk.android.ui.device.DevicePage
import com.crossdesk.android.ui.home.HomePage
import com.crossdesk.android.ui.home.SearchActions
import com.crossdesk.android.ui.parts.OnBack
import com.crossdesk.android.ui.people.PeopleActions
import com.crossdesk.android.ui.people.PersonPage
import com.crossdesk.android.ui.session.NoteActions
import com.crossdesk.android.ui.session.NotePage
import com.crossdesk.android.ui.session.SessionActions
import com.crossdesk.android.ui.session.SessionPage
import com.crossdesk.android.ui.session.VideoView
import com.crossdesk.android.ui.settings.SettingsActions
import com.crossdesk.android.ui.settings.SettingsPage
import com.crossdesk.android.viewer.LiveSession
import com.crossdesk.android.viewer.SessionView
import com.crossdesk.android.viewer.Target
import uniffi.crossdesk_ffi.Overview
import uniffi.crossdesk_ffi.People
import uniffi.crossdesk_ffi.Person

/** Connects each page to what it shows and does. */
@Composable
fun PageOf(
    app: AppModels,
    page: ShownPage,
    overview: Overview,
    openSheet: (OpenSheet) -> Unit,
) {
    val back = {
        app.tasks.forgetProblem()
        app.navigation.back()
    }
    // A page whose device is gone already shows the first page.
    OnBack(isEnabled = page != ShownPage.Home, back)
    when (page) {
        ShownPage.Home -> Home(app, overview)
        ShownPage.Access -> AccessPageOf(app, overview, back)
        ShownPage.Activity -> ActivityPage(overview.activity, back)
        ShownPage.Settings -> SettingsPageOf(app, overview, back)
        is ShownPage.AboutDevice -> {
            val device = page.device
            DevicePage(
                device = device,
                onBack = back,
                onConnect = { app.sessions.connect(Target(device.id, device.name, device.platform)) },
                onForget = { openSheet(OpenSheet.Forget(device.id, device.name)) },
            )
        }
        is ShownPage.AboutPerson -> PersonPageOf(app, page.person, back)
    }
}

@Composable
private fun PersonPageOf(
    app: AppModels,
    person: Person,
    back: () -> Unit,
) {
    val problem by app.tasks.problem.collectAsState()
    val id = person.sessionId
    PersonPage(
        person = person,
        problem = problem.about(Subject.PERSON),
        onBack = back,
        onAllow = { right, on -> app.tasks.start(Subject.PERSON) { app.core.allow(id, right, on) } },
        onEnd = {
            app.tasks.start(Subject.PERSON) { app.core.endPerson(id) }
            app.navigation.open(Place.Home)
        },
    )
}

@Composable
private fun Home(
    app: AppModels,
    overview: Overview,
) {
    val search by app.navigation.search.collectAsState()
    val progress by app.access.progress.collectAsState()
    HomePage(
        overview = overview,
        access = progress.picked ?: overview.access.choice,
        search = search,
        actions = SearchActions(app.navigation::type, app.navigation::connectToTyped),
        onOpen = app.navigation::open,
    )
}

@Composable
private fun AccessPageOf(
    app: AppModels,
    overview: Overview,
    back: () -> Unit,
) {
    val progress by app.access.progress.collectAsState()
    val canBeControlled by app.canBeControlled.collectAsState()
    val areNoticesOff by app.notices.areOff.collectAsState()
    val problem by app.tasks.problem.collectAsState()
    AccessPage(
        view =
            AccessView(
                choice = progress.picked ?: progress.passwordFor ?: overview.access.choice,
                isRefused = progress.isRefused,
                problem = progress.problem,
                canBeControlled = canBeControlled,
                areNoticesOff = areNoticesOff,
            ),
        devices = overview.devices,
        trustedProblem = problem.about(Subject.TRUSTED),
        actions =
            AccessActions(
                onChoose = app.access::choose,
                onChangePassword = app.access::changePassword,
                onMakeAsk = { device -> app.tasks.start(Subject.TRUSTED) { app.core.makeAsk(device.id) } },
            ),
        onBack = back,
    )
}

@Composable
private fun SettingsPageOf(
    app: AppModels,
    overview: Overview,
    back: () -> Unit,
) {
    val mode by app.inputModes.mode.collectAsState()
    val isSoundRefused by app.soundSharing.isRefused.collectAsState()
    val problem by app.tasks.problem.collectAsState()
    val core = app.core
    SettingsPage(
        overview = overview,
        inputMode = mode,
        isSoundRefused = isSoundRefused,
        problem = problem,
        version = app.version,
        actions =
            SettingsActions(
                onShareSound = app.soundSharing::share,
                onShareClipboard = { on -> app.tasks.start(Subject.CLIPBOARD) { core.shareClipboard(on) } },
                onShareFiles = { on -> app.tasks.start(Subject.FILES) { core.shareFiles(on) } },
                onPickMode = app.inputModes::choose,
                onPickTheme = { theme -> app.tasks.start(Subject.THEME) { core.useTheme(theme) } },
                onActivity = { app.navigation.open(Place.Activity) },
            ),
        onBack = back,
    )
}

@Composable
fun NotePageOf(
    app: AppModels,
    view: SessionView.Message,
    openSheet: (OpenSheet) -> Unit,
) {
    val target = view.target
    OnBack(action = app.sessions::close)
    NotePage(
        platform = target.platform,
        note = view.note,
        actions =
            NoteActions(
                onConnect = { password -> app.sessions.connect(target, password) },
                onForget = { openSheet(OpenSheet.Forget(target.id, target.name)) },
                onClose = app.sessions::close,
            ),
    )
}

@Composable
fun SessionPageOf(
    app: AppModels,
    live: LiveSession,
    people: People,
    video: VideoView,
    openSheet: (OpenSheet) -> Unit,
) {
    val phone = LocalPhone.current
    // A finger that starts at the edge of the picture is "Back" for Android. That must not end the session.
    OnBack(action = phone::goToBackground)
    SessionPage(
        live = live,
        peopleHere = people.persons.size,
        actions =
            SessionActions(
                onDisconnect = app.sessions::disconnect,
                onShowPeople = { openSheet(OpenSheet.People) },
                onMore = { openSheet(OpenSheet.More) },
                onFile = { row -> app.sessions.press(row, phone::showFolder) },
            ),
        video = video,
    )
}

fun peopleActions(app: AppModels) =
    PeopleActions(
        onOpen = {
            // The message about another device would cover the page.
            app.sessions.close()
            app.navigation.open(Place.OtherDevice(it.deviceId, it.sessionId))
        },
        onEnd = { person -> app.tasks.start(Subject.PERSON) { app.core.endPerson(person.sessionId) } },
        onEndAll = app.core::endEveryone,
    )
