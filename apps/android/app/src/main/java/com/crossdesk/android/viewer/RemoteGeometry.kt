package com.crossdesk.android.viewer

/** Size of the remote picture fitted inside a view, keeping its aspect ratio. */
data class FittedPicture(
    val left: Float,
    val top: Float,
    val width: Float,
    val height: Float,
)

object RemoteGeometry {
    fun fit(
        viewWidth: Float,
        viewHeight: Float,
        pictureWidth: Float,
        pictureHeight: Float,
    ): FittedPicture {
        if (viewWidth <= 0f || viewHeight <= 0f || pictureWidth <= 0f || pictureHeight <= 0f) {
            return FittedPicture(0f, 0f, 0f, 0f)
        }
        val scale = minOf(viewWidth / pictureWidth, viewHeight / pictureHeight)
        val width = pictureWidth * scale
        val height = pictureHeight * scale
        return FittedPicture((viewWidth - width) / 2f, (viewHeight - height) / 2f, width, height)
    }

    /** View coordinates to remote 0..1 coordinates, clamped to the picture. */
    fun toRemote(
        x: Float,
        y: Float,
        picture: FittedPicture,
    ): Pair<Float, Float> {
        if (picture.width <= 0f || picture.height <= 0f) return 0f to 0f
        val remoteX = ((x - picture.left) / picture.width).coerceIn(0f, 1f)
        val remoteY = ((y - picture.top) / picture.height).coerceIn(0f, 1f)
        return remoteX to remoteY
    }
}
