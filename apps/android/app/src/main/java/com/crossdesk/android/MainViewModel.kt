package com.crossdesk.android

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import com.crossdesk.android.core.Tasks
import com.crossdesk.android.files.freeBytes
import com.crossdesk.android.host.RemoteControlService
import com.crossdesk.android.host.noticeCheck
import com.crossdesk.android.ui.AppModels
import com.crossdesk.android.viewer.SessionModel
import com.crossdesk.android.viewer.savedInputMode
import kotlinx.coroutines.Dispatchers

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
        return AppModels(
            app = app,
            canBeControlled = RemoteControlService.isOn,
            notices = noticeCheck(application),
            inputModes = inputModes,
            sessions =
                SessionModel(app.core, inputModes, app.fileNews, { freeBytes(application) }, viewModelScope, Dispatchers.IO),
            tasks = Tasks(viewModelScope, Dispatchers.IO),
            version = version(),
        )
    }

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
