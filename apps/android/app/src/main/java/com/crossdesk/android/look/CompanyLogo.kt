package com.crossdesk.android.look

import androidx.compose.foundation.Canvas
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.drawscope.scale
import uniffi.crossdesk_ffi.LogoShape
import uniffi.crossdesk_ffi.LogoStep
import uniffi.crossdesk_ffi.Point

/** The logo of the company in one colour, as large as [modifier] says. */
@Composable
fun CompanyLogo(modifier: Modifier = Modifier) {
    val look = LocalLook.current
    val width =
        look.brand.look.logo
            ?.width ?: return
    val parts = remember(look.brand) { look.brand.logo.map(::toPath) }
    val color = look.roles.frame.link.color
    Canvas(modifier) {
        scale(size.width / width.toFloat(), pivot = Offset.Zero) {
            parts.forEach { drawPath(it, color) }
        }
    }
}

/** The core tells a logo step by step, in the size that its file has. */
fun toPath(shape: LogoShape) =
    Path().apply {
        fillType = if (shape.evenOdd) PathFillType.EvenOdd else PathFillType.NonZero
        shape.steps.forEach { step ->
            when (step) {
                is LogoStep.Move -> moveTo(step.to.left, step.to.top)
                is LogoStep.Line -> lineTo(step.to.left, step.to.top)
                is LogoStep.Curve ->
                    cubicTo(step.first.left, step.first.top, step.second.left, step.second.top, step.to.left, step.to.top)
                LogoStep.Close -> close()
            }
        }
    }

private val Point.left get() = x.toFloat()
private val Point.top get() = y.toFloat()
