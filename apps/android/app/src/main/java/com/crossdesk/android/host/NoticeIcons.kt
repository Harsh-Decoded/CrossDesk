package com.crossdesk.android.host

import android.content.Context
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.font.createFontFamilyResolver
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.IconCompat
import com.crossdesk.android.look.Brand
import com.crossdesk.android.look.PICTURE_GRID
import com.crossdesk.android.look.monitor
import com.crossdesk.android.look.toPath

private const val SIZE = 96
private val ONE_TO_ONE = Density(1f)

/** The small pictures of the notices. Android uses their shape alone and gives them its own colour. */
class NoticeIcons(
    context: Context,
    private val brand: Brand,
) {
    private val measurer = TextMeasurer(createFontFamilyResolver(context), ONE_TO_ONE, LayoutDirection.Ltr)

    /** The logo of the company. A wide one is too small to read here, so it is a plain screen. */
    fun company(): ImageBitmap {
        val logo = brand.look.logo
        if (logo == null || logo.isWide) return draw { screen() }
        return draw {
            val fits = size.width / maxOf(logo.width, logo.height).toFloat()
            translate((size.width - logo.width.toFloat() * fits) / 2, (size.height - logo.height.toFloat() * fits) / 2) {
                scale(fits, pivot = Offset.Zero) { brand.logo.forEach { drawPath(toPath(it), Color.White) } }
            }
        }
    }

    /** A screen with the number of connected people cut out of it. */
    fun people(count: Int): ImageBitmap =
        draw {
            screen()
            val number = measurer.measure("$count", NUMBER)
            val left = (size.width - number.size.width) / 2
            drawText(number, topLeft = Offset(left, NUMBER_LINE - number.firstBaseline), blendMode = BlendMode.Clear)
        }

    private fun DrawScope.screen() = scale(size.width / PICTURE_GRID, pivot = Offset.Zero) { monitor(Color.White) }

    private fun draw(content: DrawScope.() -> Unit): ImageBitmap {
        val image = ImageBitmap(SIZE, SIZE)
        CanvasDrawScope().draw(ONE_TO_ONE, LayoutDirection.Ltr, Canvas(image), Size(SIZE.toFloat(), SIZE.toFloat()), content)
        return image
    }

    private companion object {
        val NUMBER = TextStyle(color = Color.Black, fontSize = 48.sp, fontWeight = FontWeight.Bold)
        const val NUMBER_LINE = 59f
    }
}

val ImageBitmap.asIcon: IconCompat get() = IconCompat.createWithBitmap(asAndroidBitmap())
