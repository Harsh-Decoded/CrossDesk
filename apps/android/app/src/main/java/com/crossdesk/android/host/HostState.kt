package com.crossdesk.android.host

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FfiHostEvent
import uniffi.crossdesk_ffi.FfiHostSession
import uniffi.crossdesk_ffi.HostListener

/** Who is connected to this phone right now. Shared by the UI and the service notification. */
object HostState {
    private val _sessions = MutableStateFlow<List<FfiHostSession>>(emptyList())
    val sessions: StateFlow<List<FfiHostSession>> = _sessions.asStateFlow()
    private val _sharing = MutableStateFlow(false)
    val sharing: StateFlow<Boolean> = _sharing.asStateFlow()

    var consent: ConsentBroker? = null
        internal set

    internal fun setSharing(active: Boolean) {
        _sharing.value = active
        if (!active) _sessions.value = emptyList()
    }

    fun listener(
        core: CrossDeskCore,
        onChange: (List<FfiHostSession>) -> Unit,
    ): HostListener =
        object : HostListener {
            override fun onEvent(event: FfiHostEvent) {
                if (event is FfiHostEvent.Transfer) return
                val sessions = core.hostSessions()
                _sessions.value = sessions
                onChange(sessions)
            }
        }
}
