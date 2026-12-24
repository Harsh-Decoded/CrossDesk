package com.crossdesk.android.viewer

import com.crossdesk.android.files.folderOf
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.crossdesk_ffi.ChosenFile
import uniffi.crossdesk_ffi.Connection
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FfiException
import uniffi.crossdesk_ffi.FfiFrame
import uniffi.crossdesk_ffi.FileAction
import uniffi.crossdesk_ffi.FileRow
import uniffi.crossdesk_ffi.Note
import uniffi.crossdesk_ffi.NoteKind
import uniffi.crossdesk_ffi.Rights
import uniffi.crossdesk_ffi.SessionNews
import uniffi.crossdesk_ffi.SessionScreen

/** The device to connect to. [id] is its ID, or an address if it told none. */
data class Target(
    val id: String,
    val name: String,
    val platform: String,
)

/** One message, or the screen of the other device. */
sealed interface SessionView {
    data class Message(
        val target: Target,
        val note: Note,
    ) : SessionView

    data class Live(
        val session: LiveSession,
    ) : SessionView
}

/** This phone at another device: the messages before and after, and the session itself. */
class SessionModel(
    private val core: CrossDeskCore,
    private val inputModes: InputModeChoice,
    private val headphones: Headphones,
    private val fileNews: Flow<FileRow>,
    private val freeBytes: () -> ULong?,
    private val scope: CoroutineScope,
    private val worker: CoroutineDispatcher,
) {
    private val _view = MutableStateFlow<SessionView?>(null)

    /** Nothing, while this phone is at no other device. */
    val view: StateFlow<SessionView?> = _view.asStateFlow()

    /** The newest one. What an older one still has to say does not count. */
    private var attempt: Attempt? = null

    /** What the person chose last, while it is looked at. */
    private var choice: Job? = null

    /** The session on the screen, if there is one. */
    private val live get() = (_view.value as? SessionView.Live)?.session

    init {
        scope.launch { fileNews.collect { live?.files?.show(it) } }
    }

    /** Without a password, the person there is asked. */
    fun connect(
        target: Target,
        password: String? = null,
    ) {
        val mine = Attempt(target)
        val note = core.connectingNote(target.id)
        headphones.forget()
        synchronized(this) {
            attempt = mine
            mine.show(note)
        }
        scope.launch {
            val answer = withContext(worker) { mine.ask(password) }
            mine.finish(answer)
        }
    }

    /** Ends the session. The other side of it is a message that says how long it was. */
    fun disconnect() {
        live?.end()
    }

    /** [look] finds out what was chosen. That can take long: the files can be in a cloud. A newer choice does not wait for it. */
    fun offerFiles(look: () -> List<ChosenFile>) {
        val files = live?.files ?: return
        choice?.cancel()
        choice = scope.launch { files.offer(withContext(worker) { look() }) }
    }

    /** The button of a line about files. [show] opens a folder, "Download/CrossDesk". */
    fun press(
        row: FileRow,
        show: (folder: String) -> Unit,
    ) {
        val files = live?.files ?: return
        when (row.action) {
            FileAction.CANCEL -> files.stop(row)
            FileAction.PASTE -> files.paste()
            FileAction.SAVE -> scope.launch(worker) { files.save(freeBytes()) }
            FileAction.SHOW -> folderOf(row.paths)?.let(show)
            FileAction.CLOSE -> files.close(row)
        }
    }

    /** Leaves the page, whatever it shows: an attempt is stopped, and a session ends. */
    fun close() {
        synchronized(this) {
            attempt = null
            _view.value = null
        }
        core.disconnect()
    }

    /** Headphones were pulled out, or another app plays now. The person can switch the sound on again. */
    fun silence() {
        live?.hearSound(false)
    }

    private fun isNewest(mine: Attempt) = synchronized(this) { attempt === mine }

    /** Does [action], unless [mine] was left or replaced. Tells whether it did. */
    private fun whileNewest(
        mine: Attempt,
        action: () -> Unit,
    ): Boolean = synchronized(this) { isNewest(mine).also { if (it) action() } }

    /** One try to connect, and the session that comes out of it. */
    private inner class Attempt(
        private var target: Target,
    ) : SessionScreen {
        private val pictures = PictureFeed()

        // News can be here before the answer that the session has started.
        private var newRights: Rights? = null
        private var noSound: String? = null
        private var hasEnded = false

        fun show(note: Note) {
            _view.value = SessionView.Message(target, note)
        }

        fun ask(password: String?): Connection =
            try {
                // It can be left before its turn comes. Then the core must not hear of it at all.
                if (isNewest(this)) core.connect(target.id, password, this) else Connection.Cancelled
            } catch (error: FfiException) {
                Connection.Refused(brokenNote(error))
            }

        fun finish(answer: Connection) {
            when (answer) {
                is Connection.Started -> {
                    // Asks the core, so nothing is locked yet.
                    val live = LiveSession(core, answer.session, pictures, inputModes, headphones)
                    val isShown = whileNewest(this) { if (!hasEnded) start(live) }
                    // Without a page, nobody could end it.
                    if (isShown) live.files.showEarlier() else live.end()
                }
                is Connection.Refused -> whileNewest(this) { show(answer.note) }
                Connection.Cancelled -> Unit
            }
        }

        private fun start(live: LiveSession) {
            newRights?.let(live::changeRights)
            live.changeNoSound(noSound)
            // A typed address turns into a device with a name once it has answered.
            target = with(live.remote) { Target(deviceId, name, platform) }
            _view.value = SessionView.Live(live)
        }

        override fun onFrame(frame: FfiFrame) = pictures.show(frame)

        override fun onNews(news: SessionNews) {
            whileNewest(this) {
                when (news) {
                    is SessionNews.Waiting -> show(news.v1)
                    is SessionNews.Rights -> changeRights(news.v1)
                    is SessionNews.NoSound -> changeNoSound(news.v1)
                    SessionNews.ClipboardReceived -> Unit
                    is SessionNews.Ended -> {
                        hasEnded = true
                        show(news.v1)
                    }
                }
            }
        }

        private fun changeRights(rights: Rights) {
            newRights = rights
            live?.changeRights(rights)
        }

        private fun changeNoSound(reason: String?) {
            noSound = reason
            live?.changeNoSound(reason)
        }
    }
}

/** Shown when the core could not even be asked. */
private fun brokenNote(error: FfiException) =
    Note(
        kind = NoteKind.FAILED,
        title = "The connection failed",
        text = error.message.orEmpty(),
        busy = false,
        code = null,
        codeHint = "",
        password = null,
        again = null,
        close = "Close",
        canForget = false,
        isThere = false,
    )
