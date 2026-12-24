package com.crossdesk.android.viewer

import com.crossdesk.android.EVERYTHING
import uniffi.crossdesk_ffi.FfiException
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.NoHandle
import uniffi.crossdesk_ffi.Quality
import uniffi.crossdesk_ffi.RemoteScreen
import uniffi.crossdesk_ffi.RemoteSession
import uniffi.crossdesk_ffi.ScreenChoice

/** A computer with two screens, the right one is the main one. Without the library of the Rust core. */
class FakeSession : RemoteSession(NoHandle) {
    val calls = mutableListOf<String>()
    val sent = mutableListOf<FfiInputEvent>()
    var isOver = false

    override fun remote() =
        RemoteScreen(
            deviceId = "FFFF",
            name = "Front desk PC",
            platform = "windows",
            isPhone = false,
            screens = listOf(ScreenChoice(3u, "Left"), ScreenChoice(4u, "Right")),
            firstScreen = 4u,
            showsPointer = true,
            rights = EVERYTHING,
            keys = emptyList(),
            buttons = emptyList(),
        )

    override fun code() = "418 902"

    override fun sendInput(event: FfiInputEvent): Boolean {
        if (isOver) throw FfiException.Failed("The session is over.")
        return sent.add(event)
    }

    override fun selectScreen(id: UInt) {
        calls += "screen $id"
    }

    override fun setQuality(quality: Quality) {
        calls += "quality $quality"
    }

    override fun setSound(on: Boolean) {
        calls += "sound $on"
    }

    override fun setClipboardSync(on: Boolean) {
        calls += "clipboard $on"
    }

    override fun end() {
        calls += "end"
    }
}
