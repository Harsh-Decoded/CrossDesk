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
    val scale = minOf(pictureWidth.toFloat() / width, pictureHeight.toFloat() / height)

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
