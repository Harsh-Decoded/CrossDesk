package com.crossdesk.android.viewer

/** A point in view pixels. */
data class ViewPoint(
    val x: Float,
    val y: Float,
)

/**
 * Zoom and pan of the remote picture. The picture is first fitted into the view
 * ([picture]), then scaled by [zoom] around the view's top-left corner and moved by the offset.
 */
data class Viewport(
    val viewWidth: Float = 0f,
    val viewHeight: Float = 0f,
    val picture: FittedPicture = FittedPicture(0f, 0f, 0f, 0f),
    val zoom: Float = 1f,
    val offsetX: Float = 0f,
    val offsetY: Float = 0f,
) {
    val isFitted get() = zoom <= MIN_ZOOM

    /** View point under the finger to a point on the fitted (unzoomed) picture. */
    fun toContent(point: ViewPoint) = ViewPoint((point.x - offsetX) / zoom, (point.y - offsetY) / zoom)

    fun toView(point: ViewPoint) = ViewPoint(point.x * zoom + offsetX, point.y * zoom + offsetY)

    /** Remote 0..1 coordinates to view pixels. */
    fun remoteToView(remote: ViewPoint): ViewPoint =
        toView(ViewPoint(picture.left + remote.x * picture.width, picture.top + remote.y * picture.height))

    fun viewToRemote(point: ViewPoint): ViewPoint {
        val content = toContent(point)
        val (x, y) = RemoteGeometry.toRemote(content.x, content.y, picture)
        return ViewPoint(x, y)
    }

    /** Where a remote point (0..1) goes when it moves by [dx] and [dy] view pixels. It stays on the picture. */
    fun moved(
        remote: ViewPoint,
        dx: Float,
        dy: Float,
    ): ViewPoint {
        val at = remoteToView(remote)
        return viewToRemote(ViewPoint(at.x + dx, at.y + dy))
    }

    fun resized(
        newViewWidth: Float,
        newViewHeight: Float,
        remoteWidth: Float,
        remoteHeight: Float,
    ): Viewport {
        val fitted = RemoteGeometry.fit(newViewWidth, newViewHeight, remoteWidth, remoteHeight)
        return copy(viewWidth = newViewWidth, viewHeight = newViewHeight, picture = fitted).clamped()
    }

    /** Zooms by [factor], keeping the content under [focus] in place. */
    fun zoomedBy(
        factor: Float,
        focus: ViewPoint,
    ): Viewport {
        val newZoom = (zoom * factor).coerceIn(MIN_ZOOM, MAX_ZOOM)
        val ratio = newZoom / zoom
        return copy(
            zoom = newZoom,
            offsetX = focus.x - (focus.x - offsetX) * ratio,
            offsetY = focus.y - (focus.y - offsetY) * ratio,
        ).clamped()
    }

    /** Back to the whole picture. */
    fun fitted(): Viewport = zoomedBy(MIN_ZOOM / zoom, ViewPoint(0f, 0f))

    /** Large enough to read: the picture covers the view, with [remote] (0..1) in the middle. */
    fun zoomedIn(remote: ViewPoint): Viewport {
        if (picture.width <= 0f || picture.height <= 0f) return this
        val covering = maxOf(viewWidth / picture.width, viewHeight / picture.height)
        val near = fitted().zoomedBy(maxOf(covering, READABLE_ZOOM), ViewPoint(0f, 0f))
        val middle = near.remoteToView(remote)
        return near.pannedBy(viewWidth / 2f - middle.x, viewHeight / 2f - middle.y)
    }

    fun pannedBy(
        dx: Float,
        dy: Float,
    ): Viewport = copy(offsetX = offsetX + dx, offsetY = offsetY + dy).clamped()

    /** Pans just enough to keep [point] (view pixels) at least [margin] away from the edges. */
    fun following(
        point: ViewPoint,
        margin: Float,
    ): Viewport {
        val dx = shiftInto(point.x, margin, viewWidth - margin)
        val dy = shiftInto(point.y, margin, viewHeight - margin)
        return if (dx == 0f && dy == 0f) this else pannedBy(dx, dy)
    }

    /** Keeps the zoomed picture covering the view, or centred when it is smaller. */
    private fun clamped(): Viewport =
        copy(
            offsetX = clampAxis(offsetX, picture.left, picture.width, viewWidth),
            offsetY = clampAxis(offsetY, picture.top, picture.height, viewHeight),
        )

    private fun clampAxis(
        offset: Float,
        start: Float,
        length: Float,
        view: Float,
    ): Float {
        val shownStart = start * zoom
        val shownLength = length * zoom
        if (shownLength <= view) return (view - shownLength) / 2f - shownStart
        return offset.coerceIn(view - shownStart - shownLength, -shownStart)
    }

    private fun shiftInto(
        value: Float,
        low: Float,
        high: Float,
    ): Float =
        when {
            value < low -> low - value
            value > high -> high - value
            else -> 0f
        }

    companion object {
        const val MIN_ZOOM = 1f
        const val MAX_ZOOM = 5f
        private const val READABLE_ZOOM = 2f
    }
}
