package com.crossdesk.android.host

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.graphics.Path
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
    override fun onServiceConnected() {
        instance = this
        _isOn.value = true
    }

    override fun onDestroy() {
        instance = null
        _isOn.value = false
        super.onDestroy()
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) = Unit

    override fun onInterrupt() = Unit

    override fun screen() = resources.displayMetrics.let { ScreenSize(it.widthPixels, it.heightPixels, it.densityDpi) }

    override fun stroke(
        points: List<ScreenPoint>,
        durationMs: Long,
    ) {
        val first = points.firstOrNull() ?: return
        val path = Path().apply { moveTo(first.x, first.y) }
        points.drop(1).forEach { (x, y) -> path.lineTo(x, y) }
        val gesture =
            GestureDescription
                .Builder()
                .addStroke(GestureDescription.StrokeDescription(path, 0, durationMs.coerceAtLeast(1)))
                .build()
        dispatchGesture(gesture, null, null)
    }

    override fun press(phoneButton: Int) {
        performGlobalAction(phoneButton)
    }

    /** Edits the focused text field: appends text, or removes the last character. */
    override fun editFocusedText(change: (String) -> String) {
        val node = rootInActiveWindow?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT) ?: return
        if (!node.isEditable) return
        val current =
            node.text
                ?.toString()
                .orEmpty()
                .takeUnless { node.isShowingHintText }
                .orEmpty()
        val arguments =
            Bundle().apply {
                putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, change(current))
            }
        node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, arguments)
    }

    override fun pressEnter() {
        val node = rootInActiveWindow?.findFocus(AccessibilityNodeInfo.FOCUS_INPUT) ?: return
        node.performAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_IME_ENTER.id)
    }

    companion object {
        @Volatile
        var instance: RemoteControlService? = null
            private set

        private val _isOn = MutableStateFlow(false)

        /** Follows the switch in Android's settings. */
        val isOn: StateFlow<Boolean> = _isOn.asStateFlow()
    }
}
