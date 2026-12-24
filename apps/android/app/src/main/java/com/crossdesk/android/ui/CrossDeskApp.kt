package com.crossdesk.android.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.unit.dp
import com.crossdesk.android.look.AppLook
import com.crossdesk.android.look.BrandTheme
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.look.color
import com.crossdesk.android.ui.parts.LocalIsBehindASheet
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.Room
import com.crossdesk.android.ui.parts.SpokenNews
import com.crossdesk.android.ui.people.AskSheet
import com.crossdesk.android.ui.people.ConnectedLine
import com.crossdesk.android.ui.session.VideoView
import com.crossdesk.android.viewer.SessionView
import uniffi.crossdesk_ffi.Overview
import uniffi.crossdesk_ffi.Theme

/** The whole app: one page at a time, who is connected below it, and the sheets on top. */
@Composable
fun CrossDeskApp(
    app: AppModels,
    room: Room,
    phone: PhoneActions,
    video: VideoView,
) {
    val overview by app.overviews.overview.collectAsState()
    val isDark =
        when (overview.settings.theme) {
            Theme.SYSTEM -> isSystemInDarkTheme()
            Theme.LIGHT -> false
            Theme.DARK -> true
        }
    val look = remember(app.brand, isDark) { AppLook(app.brand, isDark) }
    BrandTheme(look) {
        CompositionLocalProvider(LocalRoom provides room, LocalPhone provides phone) {
            Layers(app, overview, video)
        }
    }
}

/** The page, then the sheet that the person opened, then the question of someone who wants to connect. */
@Composable
private fun Layers(
    app: AppModels,
    overview: Overview,
    video: VideoView,
) {
    val roles = LocalLook.current.roles
    val view by app.sessions.view.collectAsState()
    val access by app.access.progress.collectAsState()
    var opened by remember { mutableStateOf<OpenSheet?>(null) }
    val isOver = opened?.fits(overview, view) == false
    LaunchedEffect(isOver) { if (isOver) opened = null }
    val sheet = if (access.passwordFor != null) OpenSheet.Password else opened.takeUnless { isOver }
    val ask = overview.ask

    Box(Modifier.fillMaxSize().background(roles.page.color)) {
        Layer(isBehind = sheet != null || ask != null) {
            PageAndPeople(app, overview, view, video, openSheet = { opened = it })
        }
        if (sheet != null) {
            Layer(isBehind = ask != null) { SheetContent(sheet, app, overview, view, close = { opened = null }) }
        }
        if (ask != null) {
            // The next question is a new one: nothing that was ticked before counts for it.
            key(ask.id) { AskSheet(ask) { app.core.answer(ask.id, it) } }
        }
        (view as? SessionView.Live)?.let { SpokenNews(it.session.files.news) }
    }
    SystemBarsFor(view)
}

/** What lies behind a sheet can still be seen, but a screen reader and a keyboard do not get there. */
@Composable
private fun Layer(
    isBehind: Boolean,
    content: @Composable () -> Unit,
) {
    Box(if (isBehind) Modifier.clearAndSetSemantics { } else Modifier) {
        CompositionLocalProvider(LocalIsBehindASheet provides isBehind, content = content)
    }
}

@Composable
private fun PageAndPeople(
    app: AppModels,
    overview: Overview,
    view: SessionView?,
    video: VideoView,
    openSheet: (OpenSheet) -> Unit,
) {
    if (view is SessionView.Live) {
        SessionPageOf(app, view.session, overview.people, video, openSheet)
        return
    }
    val place by app.navigation.place.collectAsState()
    val shown = shownPage(place, overview, LocalLook.current.brand.look.canBeSeen)
    val people = overview.people
    // The page of a person already shows one of them.
    val alreadyShown = if (view == null && shown is ShownPage.AboutPerson) 1 else 0
    val showsLine = people.persons.size > alreadyShown

    val room = LocalRoom.current
    Column(Modifier.fillMaxSize()) {
        Box(Modifier.weight(1f)) {
            // The line below the page keeps the distance to the end of the screen.
            val pageRoom = if (showsLine) room.copy(edges = room.edges.copy(bottom = 0.dp)) else room
            CompositionLocalProvider(LocalRoom provides pageRoom) {
                if (view is SessionView.Message) {
                    NotePageOf(app, view, openSheet)
                } else {
                    PageOf(app, shown, overview, openSheet)
                }
            }
        }
        if (showsLine) ConnectedLine(people, peopleActions(app))
    }
}

/** The bars of Android have the colours of what is next to them. */
@Composable
private fun SystemBarsFor(view: SessionView?) {
    val phone = LocalPhone.current
    val roles = LocalLook.current.roles
    val isLive = view is SessionView.Live
    val bars =
        SystemBars(
            isTopLight = roles.frame.bg.isLight,
            isBottomLight = if (isLive) roles.frame.bg.isLight else roles.page.isLight,
            // The picture of the other device needs every bit of the height.
            areHidden = isLive && LocalRoom.current.isSideways,
        )
    SideEffect { phone.showBars(bars) }
}
