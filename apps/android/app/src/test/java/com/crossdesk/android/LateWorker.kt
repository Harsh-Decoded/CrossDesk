package com.crossdesk.android

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Runnable
import kotlin.coroutines.CoroutineContext

/** Has something else to do first. */
class LateWorker : CoroutineDispatcher() {
    private val waiting = ArrayDeque<Runnable>()

    override fun dispatch(
        context: CoroutineContext,
        block: Runnable,
    ) {
        waiting += block
    }

    fun doIt() {
        while (waiting.isNotEmpty()) waiting.removeFirst().run()
    }
}
