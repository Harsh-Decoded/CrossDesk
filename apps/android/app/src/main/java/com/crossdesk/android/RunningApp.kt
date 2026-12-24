package com.crossdesk.android

import android.app.Application
import android.content.Context
import android.os.Build
import android.os.Environment
import android.provider.Settings
import com.crossdesk.android.core.AndroidClipboard
import com.crossdesk.android.core.BrandFolder
import com.crossdesk.android.core.ChangeMark
import com.crossdesk.android.core.NetworkAddresses
import com.crossdesk.android.core.OverviewStore
import com.crossdesk.android.core.WallClock
import com.crossdesk.android.core.takeOverOldTheme
import com.crossdesk.android.files.AndroidDownloads
import com.crossdesk.android.files.ReceivedFiles
import com.crossdesk.android.files.folderName
import com.crossdesk.android.host.AccessModel
import com.crossdesk.android.host.RemoteControlService
import com.crossdesk.android.host.ScreenShareService
import com.crossdesk.android.look.Brand
import com.crossdesk.android.look.loadFonts
import com.crossdesk.android.viewer.Speaker
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.MainScope
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.launch
import uniffi.crossdesk_ffi.Appearance
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.DownloadPlace
import uniffi.crossdesk_ffi.FfiException
import uniffi.crossdesk_ffi.FileRow
import java.io.File

/** What there is once the app has started. */
sealed interface AppStart {
    val brand: Brand

    class Ready(
        val app: RunningApp,
    ) : AppStart {
        override val brand = app.brand
    }

    /** The core cannot start, so there is only a message to show. */
    class Failed(
        override val brand: Brand,
        val message: String,
    ) : AppStart
}

/** What the pages and the service that shares the screen have in common. It lives as long as the app. */
class RunningApp(
    val core: CrossDeskCore,
    val appearance: Appearance,
    val brand: Brand,
    val overviews: OverviewStore,
    val access: AccessModel,
    /** News of the lines about files, also those of people at this phone. */
    val fileNews: Flow<FileRow>,
    val speaker: Speaker,
) {
    val visiblePages = VisiblePages(core::setVisible)
}

fun startApp(application: Application): AppStart {
    val appearance = Appearance(BrandFolder(application.assets), WallClock)
    val brand = loadBrand(appearance, File(application.cacheDir, "fonts"))
    val mark = ChangeMark()
    val received = receivedFiles(application, brand)
    val speaker = Speaker(application)
    val core =
        try {
            CrossDeskCore(
                application.filesDir.absolutePath,
                deviceName(application),
                AndroidClipboard(application),
                speaker,
                appearance,
                mark,
                DownloadPlace.Phone(received),
            )
        } catch (error: FfiException) {
            return AppStart.Failed(brand, error.message.orEmpty())
        }

    takeOverOldTheme(application, core)
    val overviews = OverviewStore(core, mark, Dispatchers.IO) { NetworkAddresses.current(application) }
    val scope = MainScope()
    scope.launch { overviews.follow() }
    scope.launch(Dispatchers.IO) { received.deleteLeftovers() }
    scope.launch { RemoteControlService.isOn.collect(core::setCanBeControlled) }
    NetworkAddresses.onChange(application, mark::changed)
    val access = accessModel(application, core, appearance, overviews, scope)
    return AppStart.Ready(RunningApp(core, appearance, brand, overviews, access, mark.files, speaker))
}

/** "Download/CrossDesk", with the name of the company. */
private fun receivedFiles(
    context: Context,
    brand: Brand,
) = ReceivedFiles(AndroidDownloads(context), "${Environment.DIRECTORY_DOWNLOADS}/${folderName(brand.words.company)}")

private fun loadBrand(
    appearance: Appearance,
    fontFolder: File,
): Brand {
    val look = appearance.look()
    return Brand(
        look = look,
        words = appearance.words(),
        hints = appearance.androidHints(),
        logo = appearance.logoShapes(),
        fonts = loadFonts(look, appearance.fonts(), fontFolder),
    )
}

private fun accessModel(
    context: Context,
    core: CrossDeskCore,
    appearance: Appearance,
    overviews: OverviewStore,
    scope: CoroutineScope,
) = AccessModel(core, appearance, overviews, scope, Dispatchers.IO) { ScreenShareService.stop(context) }

/** The name from Android's settings, or the model if it has none. */
private fun deviceName(context: Context): String =
    Settings.Global.getString(context.contentResolver, Settings.Global.DEVICE_NAME)?.takeIf { it.isNotBlank() }
        ?: "${Build.MANUFACTURER} ${Build.MODEL}".trim()
