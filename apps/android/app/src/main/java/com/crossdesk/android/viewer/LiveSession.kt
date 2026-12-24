package com.crossdesk.android.viewer

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FfiException
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.KeyAction
import uniffi.crossdesk_ffi.Quality
import uniffi.crossdesk_ffi.RemoteSession
import uniffi.crossdesk_ffi.Rights

/** What the tools of a session are set to, and what may be done there. */
data class SessionTools(
    val rights: Rights,
    val quality: Quality = Quality.BALANCED,
    val screenId: UInt? = null,
    /** This phone plays what the other device plays. */
    val hearsSound: Boolean = true,
    /** Why nothing can be heard. Null while it can. */
    val noSound: String? = null,
    val sharesClipboard: Boolean = true,
    /** The mouse pointer of the other computer is seen. Null when that cannot be chosen there. */
    val showsPointer: Boolean? = null,
    /** The row of extra keys is open. */
    val showsKeys: Boolean = false,
)

/** The session on the screen: the other device, the tools, and the way for touches and keys. */
class LiveSession(
    private val core: CrossDeskCore,
    private val session: RemoteSession,
    val pictures: PictureFeed,
    private val inputModes: InputModeChoice,
    private val headphones: Headphones,
) {
    val remote = session.remote()

    /** "418 902": the other device shows the same code. */
    val code = session.code()
    val input = RemoteInputController(::send, inputModes.mode.value)
    val keys = SpecialKeys(::send)
    val files = SessionFiles(core, session)

    private val _tools =
        MutableStateFlow(SessionTools(remote.rights, screenId = remote.firstScreen, showsPointer = remote.showsPointer))
    val tools: StateFlow<SessionTools> = _tools.asStateFlow()

    /** Never waits: the core puts it in a queue. Called in order, so that clicks stay in order. */
    fun send(event: FfiInputEvent) = quietly { session.sendInput(event) }

    fun press(action: KeyAction) = quietly { session.pressKeys(action.codes) }

    fun swapMode() {
        val next = if (inputModes.mode.value == InputMode.MOUSE) InputMode.TOUCH else InputMode.MOUSE
        inputModes.choose(next)
        input.setMode(next)
    }

    fun flipKeys() {
        keys.letGo()
        _tools.update { it.copy(showsKeys = !it.showsKeys) }
    }

    fun pickQuality(quality: Quality) {
        _tools.update { it.copy(quality = quality) }
        session.setQuality(quality)
    }

    fun pickScreen(id: UInt) {
        _tools.update { it.copy(screenId = id) }
        session.selectScreen(id)
    }

    /** Off: the other device sends its sound no more. */
    fun hearSound(on: Boolean) {
        _tools.update { it.copy(hearsSound = on) }
        if (on) headphones.forget()
        session.setSound(on)
    }

    /** The other device says why it cannot be heard, or that it can. */
    fun changeNoSound(reason: String?) = _tools.update { it.copy(noSound = reason) }

    fun shareClipboard(on: Boolean) {
        _tools.update { it.copy(sharesClipboard = on) }
        session.setClipboardSync(on)
    }

    /** Later sessions start like that, too. */
    fun showPointer(shown: Boolean) {
        _tools.update { it.copy(showsPointer = shown) }
        core.showPointer(session, shown)
    }

    /** The person there changed what may be done. */
    fun changeRights(rights: Rights) = _tools.update { it.copy(rights = rights) }

    fun requestKeyframe() = session.requestKeyframe()

    fun end() = session.end()

    /** A key that cannot be sent is lost. If the session is over, its page says so in a moment. */
    private fun quietly(send: () -> Unit) {
        try {
            send()
        } catch (_: FfiException) {
            return
        }
    }
}
