package com.crossdesk.android.viewer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.crossdesk_ffi.FfiInputEvent
import uniffi.crossdesk_ffi.FfiMouseButton

class RemoteInputControllerTest {
    private val sent = mutableListOf<FfiInputEvent>()

    private fun controller(mode: InputMode) =
        RemoteInputController({ sent += it }, mode).apply {
            changeView { it.resized(1000f, 500f, 1920f, 1080f) }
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
    fun touchModeDragHoldsTheLeftButton() {
        val mouse = controller(InputMode.TOUCH)
        mouse.dragStart(ViewPoint(500f, 250f))
        mouse.dragBy(ViewPoint(510f, 250f), 10f, 0f)
        mouse.dragEnd()

        val buttons = sent.filterIsInstance<FfiInputEvent.Button>()
        assertEquals(listOf(true, false), buttons.map { it.pressed })
        assertEquals(sent.last(), buttons.last())
    }

    @Test
    fun aGestureThatAndroidTakesAwayClicksNothing() {
        val mouse = controller(InputMode.MOUSE)
        mouse.longPress(ViewPoint(10f, 10f))
        mouse.cancel()
        assertTrue(sent.isEmpty())

        mouse.longPress(ViewPoint(10f, 10f))
        mouse.dragBy(ViewPoint(20f, 10f), 10f, 0f)
        mouse.cancel()
        assertEquals(FfiInputEvent.Button(FfiMouseButton.LEFT, false), sent.last())
    }

    @Test
    fun turningThePhoneShowsThePictureAsItStartsThere() {
        val mouse = controller(InputMode.MOUSE)
        val screen = PictureSize(1920f, 1080f)

        mouse.layOut(PictureSize(400f, 600f), screen, startZoomedIn = true)
        assertFalse(mouse.state.value.viewport.isFitted)

        mouse.layOut(PictureSize(800f, 380f), screen, startZoomedIn = false)
        assertTrue(mouse.state.value.viewport.isFitted)
    }

    @Test
    fun theKeyboardDoesNotChangeTheZoom() {
        val mouse = controller(InputMode.MOUSE)
        val screen = PictureSize(1920f, 1080f)
        mouse.layOut(PictureSize(400f, 600f), screen, startZoomedIn = true)
        mouse.zoom(isIn = false)

        mouse.layOut(PictureSize(400f, 300f), screen, startZoomedIn = true)

        assertTrue(mouse.state.value.viewport.isFitted)
    }
}
