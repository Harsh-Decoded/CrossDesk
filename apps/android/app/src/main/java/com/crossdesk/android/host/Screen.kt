package com.crossdesk.android.host

import android.content.Context
import android.hardware.display.DisplayManager
import android.util.DisplayMetrics
import android.view.Display

/** The screen of this phone, or a picture of it, in pixels. */
data class ScreenSize(
    val width: Int,
    val height: Int,
    val densityDpi: Int,
)

/** A point on the screen, in pixels. */
data class ScreenPoint(
    val x: Float,
    val y: Float,
)

/** Hardware encoders of older phones cannot do more. */
private const val LONGEST_EDGE = 1920

/** The size of the pictures that others get. */
fun ScreenSize.forStreaming(): ScreenSize {
    val scale = (LONGEST_EDGE.toFloat() / maxOf(width, height)).coerceAtMost(1f)

    // H.264 needs even numbers.
    fun scaled(edge: Int) = (edge * scale).toInt() / 2 * 2
    return copy(width = scaled(width), height = scaled(height))
}

/** Even edges of a picture leave a border of a few pixels, also while the phone is held as at the start. */
private const val THIN_BORDER = 3f

/** How much smaller this screen is in the picture that a visitor sees. */
private fun ScreenSize.scaleIn(
    pictureWidth: Int,
    pictureHeight: Int,
) = minOf(pictureWidth.toFloat() / width, pictureHeight.toFloat() / height)

/**
 * Whether a visitor points to this screen, and not to an empty border beside it. [x] and [y] are those of
 * [pointAt].
 */
fun ScreenSize.isAt(
    x: Float,
    y: Float,
    pictureWidth: Int,
    pictureHeight: Int,
): Boolean {
    val scale = scaleIn(pictureWidth, pictureHeight)

    fun isShown(
        part: Float,
        shown: Int,
        real: Int,
    ): Boolean {
        val border = (shown - real * scale) / 2 - THIN_BORDER
        return part * shown in border..(shown - border)
    }
    return isShown(x, pictureWidth, width) && isShown(y, pictureHeight, height)
}

/**
 * Where a visitor points to on this screen. [x] and [y] go from 0 to 1 over the picture that the visitor sees.
 * Android keeps the whole screen in the middle of that picture, so there are empty borders once the phone is
 * turned. A point on a border counts as the edge of the screen beside it.
 */
fun ScreenSize.pointAt(
    x: Float,
    y: Float,
    pictureWidth: Int,
    pictureHeight: Int,
): ScreenPoint {
    val scale = scaleIn(pictureWidth, pictureHeight)

    fun onScreen(
        part: Float,
        shown: Int,
        real: Int,
    ): Float {
        val border = (shown - real * scale) / 2
        return ((part * shown - border) / scale).coerceIn(0f, real - 1f)
    }
    return ScreenPoint(onScreen(x, pictureWidth, width), onScreen(y, pictureHeight, height))
}

/**
 * All of the screen as it is held now, with the bars and the camera cutout: others see those too.
 * What Android offers instead of getRealMetrics is about windows, and a service has none.
 */
@Suppress("DEPRECATION")
fun realScreen(context: Context): ScreenSize {
    val metrics = DisplayMetrics()
    val display = context.getSystemService(DisplayManager::class.java).getDisplay(Display.DEFAULT_DISPLAY)
    display.getRealMetrics(metrics)
    return ScreenSize(metrics.widthPixels, metrics.heightPixels, metrics.densityDpi)
}
