package com.crossdesk.android.viewer

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ViewportTest {
    @Test
    fun fitsWidePictureIntoTallView() {
        val picture = RemoteGeometry.fit(1080f, 2000f, 1920f, 1080f)
        assertEquals(1080f, picture.width, 0.01f)
        assertEquals(607.5f, picture.height, 0.01f)
        assertEquals((2000f - 607.5f) / 2f, picture.top, 0.01f)
    }

    @Test
    fun mapsAndClampsTouches() {
        val picture = RemoteGeometry.fit(100f, 100f, 100f, 100f)
        assertEquals(0.5f to 0.25f, RemoteGeometry.toRemote(50f, 25f, picture))
        assertEquals(1f to 0f, RemoteGeometry.toRemote(500f, -5f, picture))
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
    fun aMovedPointStaysOnThePicture() {
        val viewport = Viewport().resized(1000f, 500f, 1000f, 500f).zoomedBy(2f, ViewPoint(0f, 0f))

        assertEquals(ViewPoint(0.25f, 0.5f), viewport.moved(ViewPoint(0.5f, 0.5f), dx = -500f, dy = 0f))
        assertEquals(ViewPoint(1f, 0f), viewport.moved(ViewPoint(0.5f, 0.5f), dx = 5000f, dy = -5000f))
    }

    @Test
    fun zoomingInFillsTheViewAroundThePointer() {
        val whole = Viewport().resized(400f, 800f, 1600f, 900f)

        val near = whole.zoomedIn(ViewPoint(0.5f, 0.5f))

        assertEquals(800f, near.picture.height * near.zoom, 0.5f)
        assertEquals(200f, near.remoteToView(ViewPoint(0.5f, 0.5f)).x, 0.5f)
        assertTrue(near.fitted().isFitted)
    }
}
