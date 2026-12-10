package com.crossdesk.android

import com.crossdesk.android.host.ConsentBroker
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import uniffi.crossdesk_ffi.FfiConsentRequest
import uniffi.crossdesk_ffi.FfiPeer
import uniffi.crossdesk_ffi.FfiPermissions
import java.util.concurrent.CompletableFuture
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

class ConsentBrokerTest {
    private fun request(id: String) =
        FfiConsentRequest(
            id = id,
            viewer = FfiPeer(name = "Laptop", deviceId = "J3NB-6YFA-9QPS", fingerprint = "ab", platform = "linux"),
            address = "192.168.1.40",
            requested = FfiPermissions(viewScreen = true, controlInput = true, clipboard = true, fileTransfer = true),
            shortAuthCode = "418 902",
        )

    /** Starts [ConsentBroker.ask] on another thread, as the core does, and waits for the prompt. */
    private fun askInBackground(
        broker: ConsentBroker,
        id: String,
    ): CompletableFuture<Boolean> {
        val answer = CompletableFuture.supplyAsync { broker.ask(request(id)).allow }
        val deadline = System.currentTimeMillis() + WAIT_MILLIS
        while (broker.pending.value == null && System.currentTimeMillis() < deadline) {
            Thread.sleep(POLL_MILLIS)
        }
        return answer
    }

    @Test
    fun dismissingARequestClosesItsPrompt() {
        val closed = AtomicInteger()
        val broker = ConsentBroker(onRequest = {}, onClosed = { closed.incrementAndGet() })
        val answer = askInBackground(broker, "one")

        broker.dismiss("one")

        assertFalse(answer.get(WAIT_MILLIS, TimeUnit.MILLISECONDS))
        assertNull(broker.pending.value)
        assertEquals(1, closed.get())
    }

    @Test
    fun dismissingAnotherRequestLeavesThePromptOpen() {
        val broker = ConsentBroker(onRequest = {})
        val answer = askInBackground(broker, "one")

        broker.dismiss("other")
        assertNotNull(broker.pending.value)

        broker.dismiss("one")
        assertFalse(answer.get(WAIT_MILLIS, TimeUnit.MILLISECONDS))
    }

    @Test
    fun aDismissalThatArrivesFirstMeansTheQuestionNeverShows() {
        var shown = false
        val broker = ConsentBroker(onRequest = { shown = true })

        broker.dismiss("early")

        assertFalse(broker.ask(request("early")).allow)
        assertFalse(shown)
        assertNull(broker.pending.value)
    }

    private companion object {
        const val WAIT_MILLIS = 5_000L
        const val POLL_MILLIS = 10L
    }
}
