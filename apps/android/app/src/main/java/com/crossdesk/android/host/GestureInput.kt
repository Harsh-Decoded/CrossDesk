package com.crossdesk.android.host

import android.accessibilityservice.AccessibilityService
import android.os.SystemClock
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FfiMouseButton
import uniffi.crossdesk_ffi.InputSink
import uniffi.crossdesk_ffi.PhoneException

/**
 * Turns remote mouse and keyboard events into touch gestures:
 * left button = touch, right button = long press, wheel = swipe.
 * Phone buttons (Back, Home, Recent apps...) arrive as key codes, see [PHONE_BUTTONS].
 */
class GestureInput(
    /** Nothing, while the accessibility service is off. */
    private val phone: () -> PhoneHands? = { RemoteControlService.instance },
    private val now: () -> Long = SystemClock::uptimeMillis,
) : InputSink {
    private var pointer = 0.5f to 0.5f

    /** Android does a touch only as a whole, so it is collected here until the button goes up. */
    private val stroke = mutableListOf<ScreenPoint>()
    private var pressedAt: Long? = null

    /** Several people can be connected, and each has a thread of its own in the core. */
    @Synchronized
    override fun inject(
        event: FfiInputEvent,
        screenWidth: UInt,
        screenHeight: UInt,
    ) {
        val hands = phone() ?: throw PhoneException.Failed("The accessibility service is off.")
        val screen = hands.screen()

        fun touched() = screen.pointAt(pointer.first, pointer.second, screenWidth.toInt(), screenHeight.toInt())

        fun isOnScreen() = screen.isAt(pointer.first, pointer.second, screenWidth.toInt(), screenHeight.toInt())

        when (event) {
            is FfiInputEvent.Pointer -> {
                pointer = event.x to event.y
                if (pressedAt != null) stroke += touched()
            }
            is FfiInputEvent.Button -> handleButton(hands, event, touched(), isOnScreen())
            is FfiInputEvent.Wheel -> {
                val start = touched()
                val end = start.copy(y = (start.y - event.dy * SCROLL_STEP_PX).coerceIn(0f, screen.height - 1f))
                // Android takes a swipe without a way for a tap.
                if (isOnScreen() && end != start) hands.stroke(listOf(start, end), SCROLL_MS)
            }
            is FfiInputEvent.Key -> if (event.pressed) handleKey(hands, event.evdev.toInt())
            is FfiInputEvent.Text -> hands.editFocusedText { it + event.text }
        }
    }

    /** Whoever was touching this phone may not do it any more, so the touch never happens. */
    @Synchronized
    override fun letGo(release: FfiInputEvent) {
        if (release is FfiInputEvent.Button && release.button == FfiMouseButton.LEFT) forgetTouch()
    }

    private fun forgetTouch() {
        stroke.clear()
        pressedAt = null
    }

    private fun handleButton(
        hands: PhoneHands,
        event: FfiInputEvent.Button,
        at: ScreenPoint,
        isOnScreen: Boolean,
    ) {
        when (event.button) {
            FfiMouseButton.LEFT ->
                when {
                    !event.pressed -> finishTouch(hands, at)
                    isOnScreen -> startTouch(at)
                }
            FfiMouseButton.RIGHT -> if (event.pressed && isOnScreen) hands.stroke(listOf(at), LONG_PRESS_MS)
            FfiMouseButton.BACK -> if (event.pressed) hands.press(AccessibilityService.GLOBAL_ACTION_BACK)
            FfiMouseButton.MIDDLE, FfiMouseButton.FORWARD -> Unit
        }
    }

    private fun startTouch(at: ScreenPoint) {
        forgetTouch()
        pressedAt = now()
        stroke += at
    }

    private fun finishTouch(
        hands: PhoneHands,
        at: ScreenPoint,
    ) {
        val start = pressedAt ?: return
        val points = stroke + at
        forgetTouch()
        hands.stroke(points, now() - start)
    }

    private fun handleKey(
        hands: PhoneHands,
        evdev: Int,
    ) {
        val phoneButton = PHONE_BUTTONS[evdev]
        when {
            phoneButton != null -> hands.press(phoneButton)
            evdev == EVDEV_BACKSPACE -> hands.editFocusedText(::withoutLastCharacter)
            evdev == EVDEV_ENTER -> hands.pressEnter()
        }
    }

    private companion object {
        const val SCROLL_STEP_PX = 120f
        const val SCROLL_MS = 150L
        const val LONG_PRESS_MS = 700L
        const val EVDEV_BACKSPACE = 14
        const val EVDEV_ENTER = 28

        /** Linux key codes the viewers send for phone buttons, and the Android action for each. */
        val PHONE_BUTTONS =
            mapOf(
                1 to AccessibilityService.GLOBAL_ACTION_BACK, // Esc on a computer keyboard
                158 to AccessibilityService.GLOBAL_ACTION_BACK,
                172 to AccessibilityService.GLOBAL_ACTION_HOME,
                580 to AccessibilityService.GLOBAL_ACTION_RECENTS,
                444 to AccessibilityService.GLOBAL_ACTION_NOTIFICATIONS,
                152 to AccessibilityService.GLOBAL_ACTION_LOCK_SCREEN,
                116 to AccessibilityService.GLOBAL_ACTION_POWER_DIALOG,
                99 to AccessibilityService.GLOBAL_ACTION_TAKE_SCREENSHOT,
            )
    }
}

/** An emoji goes as a whole, although it is two Chars. */
internal fun withoutLastCharacter(text: String) = if (text.isEmpty()) text else text.take(text.offsetByCodePoints(text.length, -1))
