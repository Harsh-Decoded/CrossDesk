package com.crossdesk.android.host

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.crossdesk_ffi.ConsentHandler
import uniffi.crossdesk_ffi.FfiConsentDecision
import uniffi.crossdesk_ffi.FfiConsentRequest
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit

/** A connection request waiting for the person holding the phone. */
class PendingConsent(
    val request: FfiConsentRequest,
) {
    internal val answer = CompletableFuture<FfiConsentDecision>()
}

/** Hands connection requests from the core to the UI and waits for the answer. */
class ConsentBroker(
    private val onRequest: (FfiConsentRequest) -> Unit,
) : ConsentHandler {
    private val _pending = MutableStateFlow<PendingConsent?>(null)
    val pending: StateFlow<PendingConsent?> = _pending.asStateFlow()

    override fun ask(request: FfiConsentRequest): FfiConsentDecision {
        val pending = PendingConsent(request)
        _pending.value = pending
        onRequest(request)
        return try {
            pending.answer.get(ANSWER_SECONDS, TimeUnit.SECONDS)
        } catch (_: Exception) {
            deny(request)
        } finally {
            _pending.compareAndSet(pending, null)
        }
    }

    fun answer(
        pending: PendingConsent,
        decision: FfiConsentDecision,
    ) {
        pending.answer.complete(decision)
        _pending.compareAndSet(pending, null)
    }

    private fun deny(request: FfiConsentRequest) = FfiConsentDecision(false, request.requested, false)

    private companion object {
        const val ANSWER_SECONDS = 55L
    }
}
