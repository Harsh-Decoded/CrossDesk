package com.crossdesk.android

import com.crossdesk.android.viewer.DeviceTarget
import com.crossdesk.android.viewer.InputMode
import com.crossdesk.android.viewer.KeyMap
import com.crossdesk.android.viewer.ModifierKey
import com.crossdesk.android.viewer.RemoteInputController
import com.crossdesk.android.viewer.SpecialKeys
import com.crossdesk.android.viewer.ViewPoint
import com.crossdesk.android.viewer.Viewport
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FfiMouseButton
import uniffi.crossdesk_ffi.FfiNearbyDevice
import uniffi.crossdesk_ffi.FfiSavedHost

class RemoteControlTest {
    private val sent = mutableListOf<FfiInputEvent>()

    private fun controller(mode: InputMode) =
        RemoteInputController({ sent += it }, mode).apply {
            changeView { it.resized(1000f, 500f, 1920f, 1080f) }
        }

    @Test
    fun zoomKeepsTheFocusPointInPlace() {
        val viewport = Viewport().resized(1000f, 500f, 1000f, 500f)
        val focus = ViewPoint(250f, 250f)
        val before = viewport.toContent(focus)
        val zoomed = viewport.zoomedBy(2f, focus)
        assertEquals(2f, zoomed.zoom, 0.001f)
        assertEquals(before.x, zoomed.toContent(focus).x, 0.001f)
        assertEquals(before.y, zoomed.toContent(focus).y, 0.001f)
    }

    @Test
    fun zoomStaysBetweenLimitsAndPictureCoversTheView() {
        val viewport = Viewport().resized(1000f, 500f, 1000f, 500f)
        assertEquals(1f, viewport.zoomedBy(0.2f, ViewPoint(0f, 0f)).zoom, 0.001f)
        val zoomed = viewport.zoomedBy(100f, ViewPoint(0f, 0f)).pannedBy(5000f, 5000f)
        assertEquals(Viewport.MAX_ZOOM, zoomed.zoom, 0.001f)
        assertEquals(0f, zoomed.offsetX, 0.001f)
        assertEquals(0f, zoomed.offsetY, 0.001f)
    }

    @Test
    fun followingPansToKeepAPointVisible() {
        val zoomed = Viewport().resized(1000f, 500f, 1000f, 500f).zoomedBy(2f, ViewPoint(0f, 0f))
        val moved = zoomed.following(ViewPoint(1200f, 100f), 50f)
        assertEquals(-250f, moved.offsetX, 0.001f)
        assertEquals(0f, moved.offsetY, 0.001f)
    }

    @Test
    fun touchModeTapClicksWhereTheFingerIs() {
        controller(InputMode.TOUCH).tap(ViewPoint(500f, 250f))
        val pointer = sent.first() as FfiInputEvent.Pointer
        assertEquals(0.5f, pointer.x, 0.01f)
        assertEquals(0.5f, pointer.y, 0.01f)
        assertEquals(FfiInputEvent.Button(FfiMouseButton.LEFT, true), sent[1])
        assertEquals(FfiInputEvent.Button(FfiMouseButton.LEFT, false), sent[2])
    }

    @Test
    fun mouseModeDragMovesTheCursorRelatively() {
        val mouse = controller(InputMode.MOUSE)
        val pictureWidth = mouse.state.value.viewport.picture.width
        mouse.dragBy(ViewPoint(0f, 0f), pictureWidth / 4f, 0f)
        mouse.dragEnd()
        val pointer = sent.single() as FfiInputEvent.Pointer
        assertEquals(0.75f, pointer.x, 0.01f)
        assertEquals(0.5f, pointer.y, 0.01f)
    }

    @Test
    fun longPressWithoutMovingIsARightClick() {
        val mouse = controller(InputMode.MOUSE)
        mouse.longPress(ViewPoint(10f, 10f))
        mouse.dragEnd()
        assertEquals(
            listOf(FfiInputEvent.Button(FfiMouseButton.RIGHT, true), FfiInputEvent.Button(FfiMouseButton.RIGHT, false)),
            sent,
        )
    }

    @Test
    fun longPressThenMoveDragsWithTheLeftButton() {
        val mouse = controller(InputMode.MOUSE)
        mouse.longPress(ViewPoint(10f, 10f))
        mouse.dragBy(ViewPoint(20f, 10f), 10f, 0f)
        mouse.dragEnd()
        assertEquals(FfiInputEvent.Button(FfiMouseButton.LEFT, true), sent.first())
        assertEquals(FfiInputEvent.Button(FfiMouseButton.LEFT, false), sent.last())
    }

    @Test
    fun scrollSendsOneWheelStepPerFortyPixels() {
        val mouse = controller(InputMode.MOUSE)
        mouse.scroll(-100f)
        assertEquals(listOf(FfiInputEvent.Wheel(0, 1), FfiInputEvent.Wheel(0, 1)), sent)
    }

    @Test
    fun stickyModifiersWrapTheNextKeyOnly() {
        val keys = SpecialKeys { sent += it }
        keys.toggle(ModifierKey.CTRL)
        keys.press(46)
        keys.press(46)
        val ctrl = ModifierKey.CTRL.evdev.toUInt()
        assertEquals(
            listOf(
                FfiInputEvent.Key(ctrl, true),
                FfiInputEvent.Key(46u, true),
                FfiInputEvent.Key(46u, false),
                FfiInputEvent.Key(ctrl, false),
                FfiInputEvent.Key(46u, true),
                FfiInputEvent.Key(46u, false),
            ),
            sent,
        )
        assertTrue(keys.held.value.isEmpty())
    }

    @Test
    fun extraKeysIncludeAllFunctionKeys() {
        val labels = KeyMap.extraKeys.map { it.label }
        assertTrue((1..12).all { "F$it" in labels })
        assertEquals(88, KeyMap.extraKeys.first { it.label == "F12" }.evdev)
        assertEquals(59, KeyMap.extraKeys.first { it.label == "F1" }.evdev)
        assertEquals(46, KeyMap.charToEvdev('c'))
    }

    @Test
    fun deviceIdResolvesToANearbyAddress() {
        val nearby = listOf(FfiNearbyDevice("pc", "PC", "K7QM-2XAD-4FTR", "windows", listOf("[fe80::1]:46464", "192.168.1.5:46464")))
        val saved = listOf(FfiSavedHost("Laptop", "10.0.0.2:46464", "f", "AAAA-BBBB-CCCC", "linux", 0u))
        assertEquals("192.168.1.5:46464", DeviceTarget.resolve("k7qm 2xad 4ftr", nearby, saved))
        assertEquals("10.0.0.2:46464", DeviceTarget.resolve("AAAA-BBBB-CCCC", nearby, saved))
        assertEquals("192.168.1.9", DeviceTarget.resolve("192.168.1.9", nearby, saved))
    }
}
