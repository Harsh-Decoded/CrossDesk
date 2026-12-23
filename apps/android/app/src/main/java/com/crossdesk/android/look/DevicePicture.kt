package com.crossdesk.android.look

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Dp
import uniffi.crossdesk_ffi.ArgbColor
import uniffi.crossdesk_ffi.Roles

/** What the colour of a device says. The words beside it always say it too. */
enum class Lamp {
    /** On the network. */
    LIT,

    /** Not seen now. */
    DARK,

    /** A person is connected. Always amber, and nothing else is. */
    LIVE,
}

/** What a picture stands on. The frame has colours of its own. */
enum class Ground { CARD, PAGE, FRAME }

const val PICTURE_GRID = 32f

private class PictureColors(
    lamp: ArgbColor,
    glow: ArgbColor,
) {
    val lamp = lamp.color
    val glow = glow.color
}

/** The small screen that stands for a device. The sign on it says which system it has. */
@Composable
fun DevicePicture(
    platform: String,
    lamp: Lamp,
    size: Dp,
    modifier: Modifier = Modifier,
    ground: Ground = Ground.CARD,
) {
    val colors = pictureColors(LocalLook.current.roles, lamp, ground)
    Canvas(modifier.size(size)) {
        scale(this.size.width / PICTURE_GRID, pivot = Offset.Zero) {
            when (platform) {
                "windows" -> windows(colors)
                "linux" -> linux(colors)
                "android" -> android(colors)
                "ios" -> iphone(colors)
                else -> monitor(colors.lamp)
            }
        }
    }
}

/** The amber screen with a number: how many people are connected. */
@Composable
fun CountPicture(
    count: Int,
    size: Dp,
    modifier: Modifier = Modifier,
    ground: Ground = Ground.CARD,
) {
    val look = LocalLook.current
    val colors = pictureColors(look.roles, Lamp.LIVE, ground)
    val measurer = rememberTextMeasurer()
    Canvas(modifier.size(size)) {
        val unit = this.size.width / PICTURE_GRID
        scale(unit, pivot = Offset.Zero) { monitor(colors.lamp) }
        // Drawn in the size of the picture, not in the text size of the phone.
        val number = measurer.measure("$count", look.text.strong.copy(color = colors.glow, fontSize = (NUMBER_SIZE * unit).toSp()))
        val left = (this.size.width - number.size.width) / 2
        drawText(number, topLeft = Offset(left, NUMBER_LINE * unit - number.firstBaseline))
    }
}

private const val NUMBER_SIZE = 14f
private const val NUMBER_LINE = 19f

private fun pictureColors(
    roles: Roles,
    lamp: Lamp,
    ground: Ground,
): PictureColors {
    val frame = roles.frame
    // A dark or coloured frame does not reach over the page of a phone, a pale one does.
    val onFrame = ground == Ground.FRAME || (ground == Ground.PAGE && frame.pale)
    return when (lamp) {
        Lamp.LIT -> if (onFrame) PictureColors(frame.lit, frame.onLit) else PictureColors(roles.lit, roles.onLit)
        Lamp.DARK -> if (onFrame) PictureColors(frame.unlit, frame.onUnlit) else PictureColors(roles.unlit, roles.onUnlit)
        Lamp.LIVE -> if (onFrame) PictureColors(frame.live, frame.onLive) else PictureColors(roles.live, roles.onLive)
    }
}

// The drawings of docs/design/src/parts.py, on a grid of 32 by 32.

private val WINDOWS_SIGN = path("M11.5 9.5h4v4h-4zM16.5 9.5h4v4h-4zM11.5 14.5h4v4h-4zM16.5 14.5h4v4h-4z")
private val LINUX_SIGN = path("M10.5 10l4.5 4l-4.5 4M16.5 18h5")
private val ANDROID_HEAD = path("M11 18.5a5 5 0 0 1 10 0z")
private val ANDROID_EARS = path("M12.2 12l1.5 2.2M19.8 12l-1.5 2.2")

private const val LINUX_STROKE = 2f
private const val EAR_STROKE = 1.2f

private fun path(data: String): Path = PathParser().parsePathString(data).toPath()

private fun DrawScope.windows(colors: PictureColors) {
    monitor(colors.lamp)
    drawPath(WINDOWS_SIGN, colors.glow)
}

private fun DrawScope.linux(colors: PictureColors) {
    monitor(colors.lamp)
    drawPath(LINUX_SIGN, colors.glow, style = Stroke(LINUX_STROKE))
}

private fun DrawScope.android(colors: PictureColors) {
    box(colors.lamp, x = 7.5f, y = 1.5f, width = 17f, height = 29f, corner = 3.5f)
    drawPath(ANDROID_HEAD, colors.glow)
    drawPath(ANDROID_EARS, colors.glow, style = Stroke(EAR_STROKE))
}

private fun DrawScope.iphone(colors: PictureColors) {
    box(colors.lamp, x = 7.5f, y = 1.5f, width = 17f, height = 29f, corner = 4.5f)
    box(colors.glow, x = 12.5f, y = 4f, width = 7f, height = 2.2f, corner = 1.1f)
}

/** The screen without a sign on it, on a grid of 32 by 32. */
fun DrawScope.monitor(color: Color) {
    box(color, x = 1f, y = 4f, width = 30f, height = 20f, corner = 3f)
    box(color, x = 9f, y = 26f, width = 14f, height = 2.5f, corner = 1.25f)
}

private fun DrawScope.box(
    color: Color,
    x: Float,
    y: Float,
    width: Float,
    height: Float,
    corner: Float,
) = drawRoundRect(color, Offset(x, y), Size(width, height), CornerRadius(corner))
