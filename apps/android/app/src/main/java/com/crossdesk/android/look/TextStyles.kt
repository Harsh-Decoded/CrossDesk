package com.crossdesk.android.look

import androidx.compose.runtime.Immutable
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

/** The fonts of the brand, or the ones of the phone. */
@Immutable
class BrandFonts(
    val body: FontFamily,
    val heading: FontFamily,
)

/** The sizes of docs/design: 16, 14 and 12 for text, 20 for titles, 28 for the code. */
@Immutable
class TextStyles(
    fonts: BrandFonts,
) {
    val body = style(fonts.body, 16.sp, 22.sp)
    val strong = body.copy(fontWeight = FontWeight.SemiBold)
    val small = style(fonts.body, 14.sp, 20.sp)
    val tiny = style(fonts.body, 12.sp, 16.sp)

    val title = heading(fonts, 20.sp, 26.sp)
    val section = heading(fonts, 14.sp, 20.sp)

    /** The other device, above its screen. */
    val deviceName = heading(fonts, 16.sp, 22.sp)
    val company = heading(fonts, 20.sp, 24.sp)
    val ownId = title.copy(letterSpacing = 0.02.em)

    /** Both people compare these digits, so all of them have the same width. */
    val code = heading(fonts, 28.sp, 36.sp).copy(letterSpacing = 0.03.em, fontFeatureSettings = "tnum")
}

private fun heading(
    fonts: BrandFonts,
    size: TextUnit,
    line: TextUnit,
) = style(fonts.heading, size, line).copy(fontWeight = FontWeight.SemiBold)

private fun style(
    family: FontFamily,
    size: TextUnit,
    line: TextUnit,
) = TextStyle(
    fontFamily = family,
    fontSize = size,
    lineHeight = line,
    // The space above and below a line is the same, as in the design.
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
)
