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
class GestureInput : InputSink {
    private var pointer = 0.5f to 0.5f
    private val stroke = mutableListOf<Pair<Float, Float>>()
    private var pressedAt = 0L

    /** Several people can be connected, and each has a thread of its own in the core. */
    @Synchronized
    override fun inject(
        event: FfiInputEvent,
        screenWidth: UInt,
        screenHeight: UInt,
    ) {
        val service =
            RemoteControlService.instance
                ?: throw PhoneException.Failed("The accessibility service is off.")
        val (width, height) = service.screenSize()

        fun pixel(point: Pair<Float, Float>) = point.first * width to point.second * height

        when (event) {
            is FfiInputEvent.Pointer -> {
                pointer = event.x to event.y
                if (pressedAt != 0L) stroke += pixel(pointer)
            }
            is FfiInputEvent.Button -> handleButton(service, event, ::pixel)
            is FfiInputEvent.Wheel -> {
                val (x, y) = pixel(pointer)
                val distance = event.dy * SCROLL_STEP_PX
                service.stroke(listOf(x to y, x to (y - distance).coerceIn(0f, height.toFloat())), SCROLL_MS)
            }
            is FfiInputEvent.Key -> if (event.pressed) handleKey(service, event.evdev.toInt())
            is FfiInputEvent.Text -> service.editFocusedText { it + event.text }
        }
    }

    private fun handleButton(
        service: RemoteControlService,
        event: FfiInputEvent.Button,
        pixel: (Pair<Float, Float>) -> Pair<Float, Float>,
    ) {
        when (event.button) {
            FfiMouseButton.LEFT ->
                if (event.pressed) {
                    pressedAt = SystemClock.uptimeMillis()
                    stroke.clear()
                    stroke += pixel(pointer)
                } else if (pressedAt != 0L) {
                    stroke += pixel(pointer)
                    service.stroke(stroke.toList(), SystemClock.uptimeMillis() - pressedAt)
                    pressedAt = 0L
                }
            FfiMouseButton.RIGHT -> if (event.pressed) service.stroke(listOf(pixel(pointer)), LONG_PRESS_MS)
            FfiMouseButton.BACK -> if (event.pressed) service.performGlobalAction(AccessibilityService.GLOBAL_ACTION_BACK)
            FfiMouseButton.MIDDLE, FfiMouseButton.FORWARD -> Unit
        }
    }

    private fun handleKey(
        service: RemoteControlService,
        evdev: Int,
    ) {
        val globalAction = PHONE_BUTTONS[evdev]
        when {
            globalAction != null -> service.performGlobalAction(globalAction)
            evdev == EVDEV_BACKSPACE -> service.editFocusedText(::withoutLastCharacter)
            evdev == EVDEV_ENTER -> service.pressEnter()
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
