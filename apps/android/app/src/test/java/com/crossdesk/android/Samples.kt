package com.crossdesk.android

import uniffi.crossdesk_ffi.Access
import uniffi.crossdesk_ffi.AccessState
import uniffi.crossdesk_ffi.ActivityLog
import uniffi.crossdesk_ffi.Device
import uniffi.crossdesk_ffi.DeviceList
import uniffi.crossdesk_ffi.FileAction
import uniffi.crossdesk_ffi.FileRow
import uniffi.crossdesk_ffi.Note
import uniffi.crossdesk_ffi.NoteKind
import uniffi.crossdesk_ffi.Overview
import uniffi.crossdesk_ffi.People
import uniffi.crossdesk_ffi.Person
import uniffi.crossdesk_ffi.Rights
import uniffi.crossdesk_ffi.SettingsState
import uniffi.crossdesk_ffi.Theme
import uniffi.crossdesk_ffi.ThisDevice
import uniffi.crossdesk_ffi.Words

val EVERYTHING = Rights(hear = true, control = true, clipboard = true, files = true)
val ONLY_WATCH = Rights(hear = false, control = false, clipboard = false, files = false)

fun device(
    id: String,
    name: String = "Device $id",
) = Device(
    id = id,
    name = name,
    platform = "windows",
    system = "Windows",
    address = "192.168.1.31",
    near = true,
    saved = true,
    trusted = false,
    `when` = "08:40",
    last = "Today at 08:40",
    about = "Windows, on your network now",
    rule = "",
    may = "",
    lastVisit = "",
    search = "$name $id 192.168.1.31".lowercase(),
)

fun person(
    sessionId: String,
    deviceId: String,
) = Person(
    sessionId = sessionId,
    deviceId = deviceId,
    name = "Device $deviceId",
    platform = "windows",
    address = "192.168.1.31",
    rights = ONLY_WATCH,
    canHear = false,
    controls = false,
    summary = "Watches, since 09:14",
    about = "Windows, connected since 09:14",
    how = "You allowed it at 09:14",
    endLabel = "End the session of Device $deviceId",
)

fun overview(
    access: Access = Access.NOBODY,
    isPasswordSet: Boolean = false,
    persons: List<Person> = emptyList(),
    near: List<Device> = emptyList(),
    saved: List<Device> = emptyList(),
    files: List<FileRow> = emptyList(),
) = Overview(
    here = ThisDevice("R7WD-3KUE-5BNA", "My phone", "android", "This phone, Android", emptyList()),
    access = AccessState(access, isPasswordSet, "", EVERYTHING, false, null),
    ask = null,
    people = People(persons, "${persons.size} connected", ""),
    devices = DeviceList(near, saved, emptyList(), "", ""),
    files = files,
    activity = ActivityLog(emptyList(), emptyList(), emptyList(), "", ""),
    settings = SettingsState(true, true, false, "", 46464u, Theme.SYSTEM, false),
)

/** A line in the session of FakeSession. */
fun fileRow(
    id: String,
    action: FileAction = FileAction.CANCEL,
    note: String = "",
    sessionId: String = "session",
    paths: List<String> = emptyList(),
) = FileRow(
    id = id,
    sessionId = sessionId,
    name = "plan.pdf",
    note = note,
    hint = null,
    busy = action == FileAction.CANCEL,
    percent = 0u,
    action = action,
    actionLabel = action.name,
    paths = paths,
    problem = false,
    over = false,
)

fun note(
    kind: NoteKind,
    title: String,
) = Note(
    kind = kind,
    title = title,
    text = "",
    busy = false,
    code = null,
    codeHint = "",
    password = null,
    again = null,
    close = "Close",
    canForget = false,
    isThere = true,
)

val WORDS =
    Words(
        company = "CrossDesk",
        here = "phone",
        access = emptyList(),
        qualities = emptyList(),
        themes = emptyList(),
        logFilters = emptyList(),
        mayHear = "",
        mayControl = "",
        mayClipboard = "",
        mayFiles = "",
        soundHint = "",
        notSaved = "",
        nothingFound = "",
        severalFound = "Several devices have this name.",
        noNetwork = "",
        firstStart = "",
        mouseHint = "",
        touchHint = "",
    )
