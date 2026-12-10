package com.crossdesk.android.viewer

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.crossdesk.android.crossDesk
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import uniffi.crossdesk_ffi.ConnectAttempt
import uniffi.crossdesk_ffi.DiscoveryListener
import uniffi.crossdesk_ffi.FfiAuthMethod
import uniffi.crossdesk_ffi.FfiFrame
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FfiNearbyDevice
import uniffi.crossdesk_ffi.FfiPermissions
import uniffi.crossdesk_ffi.FfiSavedHost
import uniffi.crossdesk_ffi.FfiSessionInfo
import uniffi.crossdesk_ffi.FfiViewerEvent
import uniffi.crossdesk_ffi.RemoteSession
import uniffi.crossdesk_ffi.ViewerListener
import java.util.concurrent.atomic.AtomicInteger

sealed interface ViewerState {
    data object Idle : ViewerState

    data class Connecting(
        val address: String,
    ) : ViewerState

    data class Awaiting(
        val address: String,
        val code: String,
    ) : ViewerState

    data class Live(
        val info: FfiSessionInfo,
        val permissions: FfiPermissions,
        val clipboardSync: Boolean = true,
    ) : ViewerState
}

/** A password means signing in with it. Without one the other person is asked; devices they trust get in at once. */
fun authMethodFor(password: String): FfiAuthMethod = if (password.isEmpty()) FfiAuthMethod.ATTENDED else FfiAuthMethod.PASSWORD

/** Connects to other devices and keeps the session state for the UI. */
class ViewerViewModel(
    application: Application,
) : AndroidViewModel(application) {
    private val core = application.crossDesk
    private val _state = MutableStateFlow<ViewerState>(ViewerState.Idle)
    val state: StateFlow<ViewerState> = _state.asStateFlow()
    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message.asStateFlow()
    private val _nearby = MutableStateFlow<List<FfiNearbyDevice>>(emptyList())
    val nearby: StateFlow<List<FfiNearbyDevice>> = _nearby.asStateFlow()
    private val _saved = MutableStateFlow(savedByRecency())
    val saved: StateFlow<List<FfiSavedHost>> = _saved.asStateFlow()

    @Volatile var frameSink: ((FfiFrame) -> Unit)? = null
    private var session: RemoteSession? = null

    /** The connection being made right now. Cancelling it lets the other device close its questions. */
    private var connecting: ConnectAttempt? = null

    /**
     * Counts connection attempts. An answer or event from an earlier attempt (cancelled, or
     * replaced by a new one) must never change the state of the current one.
     */
    private val attempts = AtomicInteger()

    private fun isCurrent(attempt: Int) = attempt == attempts.get()

    private fun listenerFor(attempt: Int) =
        object : ViewerListener {
            override fun onFrame(frame: FfiFrame) {
                if (isCurrent(attempt)) frameSink?.invoke(frame)
            }

            override fun onEvent(event: FfiViewerEvent) {
                if (isCurrent(attempt)) handle(event)
            }
        }

    private fun handle(event: FfiViewerEvent) {
        when (event) {
            is FfiViewerEvent.AwaitingApproval -> {
                val current = _state.value
                if (current is ViewerState.Connecting) {
                    _state.value = ViewerState.Awaiting(current.address, event.shortAuthCode)
                }
            }
            is FfiViewerEvent.PermissionsChanged -> {
                val current = _state.value
                if (current is ViewerState.Live) _state.value = current.copy(permissions = event.permissions)
            }
            is FfiViewerEvent.Disconnected -> {
                session = null
                _state.value = ViewerState.Idle
                _message.value = event.reason
            }
            is FfiViewerEvent.Transfer, FfiViewerEvent.ClipboardReceived -> Unit
        }
    }

    init {
        runCatching {
            core.startDiscovery(
                object : DiscoveryListener {
                    override fun onFound(device: FfiNearbyDevice) {
                        _nearby.value = _nearby.value.filterNot { it.instance == device.instance } + device
                    }

                    override fun onLost(instance: String) {
                        _nearby.value = _nearby.value.filterNot { it.instance == instance }
                    }
                },
            )
        }
    }

    fun connect(
        address: String,
        password: String = "",
    ) {
        // One session at a time: starting a new one ends whatever was there before.
        disconnect()
        val attempt = attempts.get()
        val handle = ConnectAttempt()
        connecting = handle
        _message.value = null
        _state.value = ViewerState.Connecting(address)
        val target = DeviceTarget.resolve(address, _nearby.value, _saved.value)
        viewModelScope.launch(Dispatchers.IO) {
            runCatching {
                core.connect(target, authMethodFor(password), password.ifEmpty { null }, true, listenerFor(attempt), handle)
            }.onSuccess { connected ->
                if (!isCurrent(attempt)) {
                    // The person cancelled or started another connection while we were waiting.
                    connected.disconnect()
                    return@onSuccess
                }
                session = connected
                val info = connected.info()
                _state.value = ViewerState.Live(info, info.permissions)
                _saved.value = savedByRecency()
            }.onFailure { error ->
                if (!isCurrent(attempt)) return@onFailure
                _state.value = ViewerState.Idle
                _message.value = error.message ?: "Could not connect."
            }
        }
    }

    /** Never blocks: the core queues the event. Called in order so clicks are not reordered. */
    fun send(event: FfiInputEvent) {
        runCatching { session?.sendInput(event) }
    }

    fun selectMonitor(id: UInt) {
        session?.selectMonitor(id)
    }

    fun setClipboardSync(enabled: Boolean) {
        session?.setClipboardSync(enabled)
        val current = _state.value
        if (current is ViewerState.Live) _state.value = current.copy(clipboardSync = enabled)
    }

    fun requestKeyframe() {
        session?.requestKeyframe()
    }

    fun disconnect() {
        attempts.incrementAndGet()
        connecting?.cancel()
        connecting = null
        session?.disconnect()
        session = null
        _state.value = ViewerState.Idle
    }

    fun forget(host: FfiSavedHost) {
        runCatching { core.forgetSavedHost(host.fingerprint) }
        _saved.value = savedByRecency()
    }

    private fun savedByRecency() = core.savedHosts().sortedByDescending { it.lastConnectedUnix }

    fun clearMessage() {
        _message.value = null
    }

    override fun onCleared() {
        core.stopDiscovery()
        disconnect()
    }
}
