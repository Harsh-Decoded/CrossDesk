package com.crossdesk.android.core

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.crossdesk_ffi.FfiException

/** What a task is about. If it fails, the page says so beside that. */
enum class Subject { SOUND, CLIPBOARD, FILES, THEME, TRUSTED, FORGET, PERSON }

data class TaskProblem(
    val subject: Subject,
    val text: String,
)

/** Small changes in the core. They run in the background, because the core writes them to a file. */
class Tasks(
    private val scope: CoroutineScope,
    private val worker: CoroutineDispatcher,
) {
    private val _problem = MutableStateFlow<TaskProblem?>(null)
    val problem: StateFlow<TaskProblem?> = _problem.asStateFlow()

    /** Does [task], and [then] only if it worked. */
    fun start(
        subject: Subject,
        then: () -> Unit = {},
        task: () -> Unit,
    ) {
        _problem.value = null
        scope.launch {
            try {
                withContext(worker) { task() }
                then()
            } catch (error: FfiException) {
                _problem.value = TaskProblem(subject, error.message.orEmpty())
            }
        }
    }

    /** The person went to another page. */
    fun forgetProblem() {
        _problem.value = null
    }
}

/** The text of this problem, if it is about [subject]. */
fun TaskProblem?.about(subject: Subject): String? = this?.takeIf { it.subject == subject }?.text
