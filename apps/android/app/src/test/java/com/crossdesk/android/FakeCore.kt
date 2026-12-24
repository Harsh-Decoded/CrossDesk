package com.crossdesk.android

import uniffi.crossdesk_ffi.Access
import uniffi.crossdesk_ffi.Connection
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FfiException
import uniffi.crossdesk_ffi.FileRow
import uniffi.crossdesk_ffi.Found
import uniffi.crossdesk_ffi.FrameSourceFactory
import uniffi.crossdesk_ffi.HostScreen
import uniffi.crossdesk_ffi.InputSink
import uniffi.crossdesk_ffi.NoHandle
import uniffi.crossdesk_ffi.Note
import uniffi.crossdesk_ffi.NoteKind
import uniffi.crossdesk_ffi.Overview
import uniffi.crossdesk_ffi.RemoteSession
import uniffi.crossdesk_ffi.Rights
import uniffi.crossdesk_ffi.SessionScreen
import uniffi.crossdesk_ffi.SoundSource
import uniffi.crossdesk_ffi.Theme

/** Answers like the Rust core, without its library: that one only runs on a phone. */
class FakeCore(
    var overview: Overview = overview(),
) : CrossDeskCore(NoHandle) {
    /** What was called, in order. */
    val calls = mutableListOf<String>()
    var isShared = false

    /** What the last call allowed whoever has the password. */
    var passwordRights: Rights? = null
    var problem: String? = null
    var found: Found = Found.Several(emptyList())
    var files: List<FileRow> = emptyList()
    var answer: (SessionScreen) -> Connection = { Connection.Cancelled }

    override fun overview(addresses: List<String>): Overview = overview

    override fun isReachable(): Boolean = isShared

    override fun shareWith(
        video: FrameSourceFactory,
        input: InputSink,
        sound: SoundSource,
        screen: HostScreen,
    ) {
        calls += "share"
    }

    override fun setAccess(
        access: Access,
        password: String?,
        rights: Rights,
    ) {
        problem?.let { throw FfiException.Failed(it) }
        calls += listOfNotNull("access $access", password).joinToString(" ")
        passwordRights = rights
        overview = overview.copy(access = overview.access.copy(choice = access))
        isShared = access != Access.NOBODY
    }

    override fun useTheme(theme: Theme) {
        problem?.let { throw FfiException.Failed(it) }
        calls += "theme $theme"
        overview = overview.copy(settings = overview.settings.copy(theme = theme))
    }

    override fun find(text: String): Found {
        problem?.let { throw FfiException.Failed(it) }
        return found
    }

    override fun connectingNote(target: String): Note = note(NoteKind.CONNECTING, "Connecting to $target")

    override fun connect(
        target: String,
        password: String?,
        screen: SessionScreen,
    ): Connection {
        problem?.let { throw FfiException.Failed(it) }
        calls += listOfNotNull("connect $target", password).joinToString(" ")
        return answer(screen)
    }

    override fun showPointer(
        session: RemoteSession,
        shown: Boolean,
    ) {
        calls += "pointer $shown"
    }

    override fun filesOf(sessionId: String): List<FileRow> = files.filter { it.sessionId == sessionId }

    override fun closeFile(fileId: String) {
        calls += "close file $fileId"
    }

    override fun disconnect() {
        calls += "disconnect"
    }
}
