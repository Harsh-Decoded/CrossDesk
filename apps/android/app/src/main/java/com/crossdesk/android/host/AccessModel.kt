package com.crossdesk.android.host

import com.crossdesk.android.core.OverviewStore
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.receiveAsFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import uniffi.crossdesk_ffi.Access
import uniffi.crossdesk_ffi.Appearance
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FfiException
import uniffi.crossdesk_ffi.FrameSourceFactory
import uniffi.crossdesk_ffi.HostScreen
import uniffi.crossdesk_ffi.InputSink
import uniffi.crossdesk_ffi.SoundSource

val Access.needsPassword get() = this == Access.ASK_OR_PASSWORD || this == Access.ONLY_PASSWORD

/** What is still on its way between choosing who can connect and the core knowing it. */
data class AccessProgress(
    /** Shown as chosen, until the core has done it. */
    val picked: Access? = null,
    /** The question for a new password is open. It is for this choice. */
    val passwordFor: Access? = null,
    /** Android asked whether the screen may be shared, and the answer was no. */
    val isRefused: Boolean = false,
    val problem: String? = null,
)

/** What the core needs to share the screen. */
class SharingPorts(
    val video: FrameSourceFactory,
    val input: InputSink,
    val sound: SoundSource,
    val screen: HostScreen,
)

/**
 * "Who can connect". The core decides who gets in, but Android has to allow sharing the screen
 * first: it asks its own question, and then a service of the app shares the screen.
 */
class AccessModel(
    private val core: CrossDeskCore,
    private val appearance: Appearance,
    private val overviews: OverviewStore,
    private val scope: CoroutineScope,
    private val worker: CoroutineDispatcher,
    private val stopService: () -> Unit,
) {
    private val _progress = MutableStateFlow(AccessProgress())
    val progress: StateFlow<AccessProgress> = _progress.asStateFlow()

    private val _questions = Channel<Unit>(Channel.CONFLATED)

    /** Each time, Android has to ask whether the screen may be shared. */
    val questions: Flow<Unit> = _questions.receiveAsFlow()

    /** Waits until Android has said yes. */
    private var waiting: NewAccess? = null
    private val oneAtATime = Mutex()

    fun choose(access: Access) {
        val isPasswordSet = overviews.overview.value.access.passwordSet
        if (access.needsPassword && !isPasswordSet) {
            _progress.value = AccessProgress(passwordFor = access)
        } else {
            use(NewAccess(access))
        }
    }

    fun changePassword() {
        _progress.value = AccessProgress(passwordFor = overviews.overview.value.access.choice)
    }

    /** Nothing changes: it is the choice before again. */
    fun cancelPassword() {
        _progress.value = AccessProgress()
    }

    /** Uses the password, or says what is wrong with it. [canHear]: whoever has it may hear what this phone plays. */
    fun savePassword(
        password: String,
        repeated: String,
        canHear: Boolean,
    ): String? {
        val access = _progress.value.passwordFor ?: return null
        val problem = appearance.passwordProblem(password, repeated)
        if (problem == null) use(NewAccess(access, password, canHear))
        return problem
    }

    /** The answer to Android's question was no. */
    fun refused() {
        waiting = null
        _progress.value = AccessProgress(isRefused = true)
    }

    /** Android said yes, and the service is ready to share the screen. */
    fun start(ports: SharingPorts) {
        val new = waiting
        waiting = null
        if (new == null) {
            stopService()
        } else {
            tell(new) { core.shareWith(ports.video, ports.input, ports.sound, ports.screen) }
        }
    }

    fun turnOff() = use(NewAccess(Access.NOBODY))

    private fun use(new: NewAccess) {
        _progress.value = AccessProgress(picked = new.access)
        if (new.access == Access.NOBODY || core.isReachable()) {
            waiting = null
            tell(new)
        } else {
            waiting = new
            _questions.trySend(Unit)
        }
    }

    private fun tell(
        new: NewAccess,
        before: () -> Unit = {},
    ) {
        scope.launch {
            oneAtATime.withLock {
                try {
                    withContext(worker) {
                        before()
                        val rights = overviews.overview.value.access.passwordRights
                        core.setAccess(new.access, new.password, rights.copy(hear = new.canHear))
                    }
                } catch (error: FfiException) {
                    _progress.update { it.copy(problem = error.message) }
                }
                // Without this, Android would go on showing that the screen is shared.
                if (new.access == Access.NOBODY || !core.isReachable()) stopService()
                overviews.renew()
                _progress.update { if (it.picked == new.access) it.copy(picked = null) else it }
            }
        }
    }
}

/** Not a data class, so that the password never gets into a text. */
private class NewAccess(
    val access: Access,
    val password: String? = null,
    /** Whoever has the new password may hear this phone. Without a new one the core does not look at it. */
    val canHear: Boolean = false,
)
