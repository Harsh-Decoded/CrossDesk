package com.crossdesk.android

import android.Manifest
import android.app.Application
import android.content.pm.PackageManager.PERMISSION_GRANTED
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.crossdesk.android.core.Subject
import com.crossdesk.android.core.Tasks
import com.crossdesk.android.files.freeBytes
import com.crossdesk.android.host.RemoteControlService
import com.crossdesk.android.host.SoundSharing
import com.crossdesk.android.host.noticeCheck
import com.crossdesk.android.ui.AppModels
import com.crossdesk.android.viewer.SessionModel
import com.crossdesk.android.viewer.savedInputMode
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch

/** Keeps the pages as they are while Android builds the activity again, for example for dark mode. */
class MainViewModel(
    application: Application,
) : AndroidViewModel(application) {
    val start = application.appStart

    /** Nothing, if the core could not start. */
    val models: AppModels? = application.runningApp?.let(::modelsFor)

    init {
        models?.core?.browse()
    }

    private fun modelsFor(app: RunningApp): AppModels {
        val application = getApplication<Application>()
        val inputModes = savedInputMode(application)
        val sessions =
            SessionModel(
                app.core,
                inputModes,
                app.speaker.headphones,
                app.fileNews,
                { freeBytes(application) },
                viewModelScope,
                Dispatchers.IO,
            )
        viewModelScope.launch { app.speaker.silenced.collect { sessions.silence() } }
        val tasks = Tasks(viewModelScope, Dispatchers.IO)
        return AppModels(
            app = app,
            canBeControlled = RemoteControlService.isOn,
            notices = noticeCheck(application),
            soundSharing = soundSharing(app, tasks),
            inputModes = inputModes,
            sessions = sessions,
            tasks = tasks,
            version = version(),
        )
    }

    private fun soundSharing(
        app: RunningApp,
        tasks: Tasks,
    ) = SoundSharing(
        isAllowed = { getApplication<Application>().checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PERMISSION_GRANTED },
        isOn = { app.overviews.overview.value.settings.shareSound },
        turn = { on -> tasks.start(Subject.SOUND) { app.core.shareSound(on) } },
    )

    private fun version(): String {
        val application = getApplication<Application>()
        return application.packageManager
            .getPackageInfo(application.packageName, 0)
            .versionName
            .orEmpty()
    }

    override fun onCleared() {
        models?.core?.stopBrowsing()
        models?.core?.disconnect()
    }
}
