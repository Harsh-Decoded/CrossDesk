package com.crossdesk.android.host

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.crossdesk.android.crossDesk
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import uniffi.crossdesk_ffi.FfiAuditRecord
import uniffi.crossdesk_ffi.FfiHostConfig
import uniffi.crossdesk_ffi.FfiHostSession
import uniffi.crossdesk_ffi.FfiPermissions
import uniffi.crossdesk_ffi.FfiTrustedDevice

/** This phone as a host: who may connect, the unattended password, trusted devices, connected people and the activity log. */
class HostViewModel(
    application: Application,
) : AndroidViewModel(application) {
    private val core = application.crossDesk
    private val _config = MutableStateFlow(core.hostConfig())
    val config: StateFlow<FfiHostConfig> = _config.asStateFlow()
    private val _unattended = MutableStateFlow(core.hasUnattendedPassword())
    val unattended: StateFlow<Boolean> = _unattended.asStateFlow()
    private val _trusted = MutableStateFlow(core.trustedDevices())
    val trusted: StateFlow<List<FfiTrustedDevice>> = _trusted.asStateFlow()
    private val _activity = MutableStateFlow<List<FfiAuditRecord>?>(null)
    val activity: StateFlow<List<FfiAuditRecord>?> = _activity.asStateFlow()
    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message.asStateFlow()

    /** Trust and the log change while sessions run, so they are read again when a page opens. */
    fun refresh() {
        _unattended.value = core.hasUnattendedPassword()
        _trusted.value = core.trustedDevices()
        viewModelScope.launch(Dispatchers.IO) { _activity.value = core.auditLog(ACTIVITY_LIMIT) }
    }

    /** Saved at once; people already connected lose what is switched off. */
    fun saveConfig(config: FfiHostConfig) {
        _config.value = config
        runCatching { core.saveHostConfig(config) }.onFailure { error ->
            _message.value = error.message ?: "Could not save the setting."
            _config.value = core.hostConfig()
        }
    }

    /** Hashing the password with Argon2 takes a moment, so it runs off the main thread. */
    fun setUnattendedPassword(password: String) {
        viewModelScope.launch(Dispatchers.Default) {
            val result = runCatching { core.setUnattendedPassword(password) }
            _message.value = result.fold({ "Password saved. Unattended access is on." }, { it.message ?: "Could not save the password." })
            _unattended.value = core.hasUnattendedPassword()
        }
    }

    fun turnOffUnattended() {
        val result = runCatching { core.clearUnattendedPassword() }
        _message.value = result.fold({ "Unattended access is off." }, { it.message ?: "Could not turn it off." })
        _unattended.value = core.hasUnattendedPassword()
    }

    fun revoke(device: FfiTrustedDevice) {
        val result = runCatching { core.revokeDevice(device.device.fingerprint) }
        _message.value =
            result.fold({ "${device.device.name} can no longer connect without asking." }, { it.message ?: "Could not remove it." })
        _trusted.value = core.trustedDevices()
    }

    fun setPermissions(
        session: FfiHostSession,
        permissions: FfiPermissions,
    ) {
        runCatching { core.setHostSessionPermissions(session.sessionId, permissions) }
            .onFailure { _message.value = it.message ?: "Could not change what they may do." }
    }

    fun endSession(session: FfiHostSession) {
        runCatching { core.endHostSession(session.sessionId) }
    }

    fun endAllSessions() = core.endAllHostSessions()

    fun clearMessage() {
        _message.value = null
    }

    private companion object {
        const val ACTIVITY_LIMIT = 200u
    }
}
