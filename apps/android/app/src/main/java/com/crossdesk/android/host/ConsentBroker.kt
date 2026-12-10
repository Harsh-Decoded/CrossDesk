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

/**
 * Hands connection requests from the core to the UI and waits for the answer. [onClosed] runs
 * when a request ends in any way, so its notification can go.
 */
class ConsentBroker(
    private val onRequest: (FfiConsentRequest) -> Unit,
    private val onClosed: () -> Unit = {},
) : ConsentHandler {
    private val _pending = MutableStateFlow<PendingConsent?>(null)
    val pending: StateFlow<PendingConsent?> = _pending.asStateFlow()
    private val lock = Any()
    private val open = HashMap<String, PendingConsent>()

    /** Requests the core gave up on before they reached [ask]: the two calls come on different threads. */
    private val dismissedEarly = LinkedHashSet<String>()

    override fun ask(request: FfiConsentRequest): FfiConsentDecision {
        val pending = PendingConsent(request)
        synchronized(lock) {
            if (dismissedEarly.remove(request.id)) return deny(request)
            open[request.id] = pending
        }
        _pending.value = pending
        onRequest(request)
        return try {
            pending.answer.get(ANSWER_SECONDS, TimeUnit.SECONDS)
        } catch (_: Exception) {
            deny(request)
        } finally {
            synchronized(lock) { open.remove(request.id) }
            _pending.compareAndSet(pending, null)
            onClosed()
        }
    }

    /** The other device gave up, or nobody answered in time: close the prompt. */
    override fun dismiss(requestId: String) {
        val pending =
            synchronized(lock) {
                val found = open[requestId]
                if (found == null) rememberEarly(requestId)
                found
            }
        pending?.let { answer(it, deny(it.request)) }
    }

    private fun rememberEarly(requestId: String) {
        dismissedEarly.add(requestId)
        // A request that already ended can be dismissed too; keep only the newest few.
        while (dismissedEarly.size > MAX_EARLY_DISMISSALS) dismissedEarly.remove(dismissedEarly.first())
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
        const val MAX_EARLY_DISMISSALS = 16
    }
}
