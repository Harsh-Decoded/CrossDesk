package com.crossdesk.android.host

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Path
import android.os.Build
import android.os.Bundle
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Accessibility service that performs remote taps, swipes and typing. Android allows
 * input injection only through this API; the user must turn it on in Settings.
 */
class RemoteControlService :
    AccessibilityService(),
    PhoneHands {
    private val password = TypedPassword<AccessibilityNodeInfo>()

    override fun onServiceConnected() {
        instance = this
        _isOn.value = true
    }

    override fun onDestroy() {
        instance = null
        _isOn.value = false
        password.forget()
        super.onDestroy()
    }

    /** Only the focus of fields is asked for, see remote_control_service.xml. */
    override fun onAccessibilityEvent(event: AccessibilityEvent?) = password.keepOnlyFor(event?.source)

    override fun onInterrupt() = Unit

    /** Nobody can type here any more. */
    fun forgetPassword() = password.forget()

    override fun screen() = realScreen(this)

    override fun stroke(
        points: List<ScreenPoint>,
        durationMs: Long,
    ) {
        val first = points.firstOrNull() ?: return
        val path = Path().apply { moveTo(first.x, first.y) }
        points.drop(1).forEach { (x, y) -> path.lineTo(x, y) }
        // Android throws for a longer one.
        val duration = durationMs.coerceIn(1, GestureDescription.getMaxGestureDuration())
        val gesture =
            GestureDescription
                .Builder()
                .addStroke(GestureDescription.StrokeDescription(path, 0, duration))
                .build()
        dispatchGesture(gesture, null, null)
    }

    override fun press(phoneButton: Int) {
        performGlobalAction(phoneButton)
    }

    /** Edits the focused text field: appends text, or removes the last character. */
    override fun editFocusedText(change: (String) -> String) {
        val field = focusedField()?.takeIf { it.isEditable } ?: return
        val shown =
            field.text
                ?.toString()
                .orEmpty()
                .takeUnless { field.isShowingHintText }
                .orEmpty()
        val text = changedText(field, shown, change) ?: return
        val arguments = Bundle().apply { putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text) }
        field.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, arguments)
    }

    private fun changedText(
        field: AccessibilityNodeInfo,
        shown: String,
        change: (String) -> String,
    ): String? {
        if (field.isPassword) return password.edit(field, shown, change)
        // An app can also show the text of a password field. What was typed before that is out of date then.
        password.forget()
        return change(shown)
    }

    /** Android 10 cannot press Enter for an app. There it only starts a new line, where that is possible. */
    override fun pressEnter() {
        val field = focusedField() ?: return
        when {
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.R ->
                field.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id)
            field.isMultiLine -> editFocusedText { it + "\n" }
        }
    }

    private fun focusedField(): AccessibilityNodeInfo? =
        rootInActiveWindow
            ?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
            // Android may answer from a cache that does not know the last letter yet.
            ?.takeIf { it.refresh() }

    companion object {
        @Volatile
        var instance: RemoteControlService? = null
            private set

        private val _isOn = MutableStateFlow(false)

        /** Follows the switch in Android's settings. */
        val isOn: StateFlow<Boolean> = _isOn.asStateFlow()
    }
}
