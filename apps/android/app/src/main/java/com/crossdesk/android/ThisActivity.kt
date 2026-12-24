package com.crossdesk.android

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.crossdesk.android.ui.PhoneActions
import com.crossdesk.android.ui.SystemBars

/** Does for the pages what only Android can do. */
class ThisActivity(
    private val activity: Activity,
    private val askForNotices: () -> Unit,
) : PhoneActions {
    val questionGuard = QuestionGuard(activity.window)
    override val isQuestionCovered = questionGuard.isCovered

    override fun protectQuestion(isOpen: Boolean) = questionGuard.protect(isOpen)

    override fun copy(text: String) {
        val clipboard = activity.getSystemService(ClipboardManager::class.java)
        clipboard.setPrimaryClip(ClipData.newPlainText(activity.getString(R.string.app_name), text))
    }

    override fun openAccessibilitySettings() = open(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS))

    override fun allowNotices() {
        if (canAskForNotices()) askForNotices() else openNoticeSettings()
    }

    /** Android asks a second time, but not a third. After that, only its settings help. */
    private fun canAskForNotices() =
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            activity.shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS)

    private fun openNoticeSettings() =
        open(Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, activity.packageName))

    override fun openAppSettings() =
        open(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", activity.packageName, null)))

    override fun openWebPage(address: String) = open(Intent(Intent.ACTION_VIEW, Uri.parse(address)))

    private fun open(intent: Intent) {
        try {
            activity.startActivity(intent)
        } catch (_: ActivityNotFoundException) {
            // A phone without a browser: there is nothing to open it with, and nothing to say.
            return
        }
    }

    override fun goToBackground() {
        // True: also if this activity was not the first one of the task.
        activity.moveTaskToBack(true)
    }

    override fun showBars(bars: SystemBars) {
        val window = activity.window
        with(WindowCompat.getInsetsController(window, window.decorView)) {
            isAppearanceLightStatusBars = bars.isTopLight
            isAppearanceLightNavigationBars = bars.isBottomLight
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            if (bars.areHidden) hide(WindowInsetsCompat.Type.systemBars()) else show(WindowInsetsCompat.Type.systemBars())
        }
    }
}
