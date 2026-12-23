package com.crossdesk.android.look

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import uniffi.crossdesk_ffi.AndroidHints
import uniffi.crossdesk_ffi.ArgbColor
import uniffi.crossdesk_ffi.LogoShape
import uniffi.crossdesk_ffi.Look
import uniffi.crossdesk_ffi.Roles
import uniffi.crossdesk_ffi.Words

/** What the core says about the brand of this app. It stays the same while the app runs. */
@Immutable
class Brand(
    val look: Look,
    val words: Words,
    val hints: AndroidHints,
    val logo: List<LogoShape>,
    val fonts: BrandFonts,
)

/** The brand in light or dark: everything a page needs to draw itself. */
@Immutable
class AppLook(
    val brand: Brand,
    isDark: Boolean,
) {
    /** Every colour, by what it is for. Pages never name a colour, only a role. */
    val roles: Roles = if (isDark) brand.look.dark else brand.look.light
    val text = TextStyles(brand.fonts)

    private val sheetCorner =
        brand.look.corners.sheet
            .toInt()
            .dp
    val round =
        RoundedCornerShape(
            brand.look.corners.phone
                .toInt()
                .dp,
        )
    val sheetRound = RoundedCornerShape(topStart = sheetCorner, topEnd = sheetCorner)
}

val LocalLook = staticCompositionLocalOf<AppLook> { error("A page needs BrandTheme around it") }

/** The core writes a colour as 0xAARRGGBB. */
val ArgbColor.color: Color
    get() = Color(toInt())

/** Everything inside is drawn in the brand. */
@Composable
fun BrandTheme(
    look: AppLook,
    content: @Composable () -> Unit,
) {
    MaterialTheme(colorScheme = materialColors(look.roles)) {
        CompositionLocalProvider(
            LocalLook provides look,
            LocalContentColor provides look.roles.ink.color,
            LocalTextStyle provides look.text.body,
            content = content,
        )
    }
}

/** Material only draws the ripple, the cursor in a field and the menu of a drop-down list. */
private fun materialColors(roles: Roles) =
    (if (roles.dark) darkColorScheme() else lightColorScheme()).copy(
        primary = roles.fill.color,
        onPrimary = roles.onFill.color,
        surface = roles.sheet.color,
        surfaceContainer = roles.sheet.color,
        surfaceTint = roles.sheet.color,
        onSurface = roles.ink.color,
        onSurfaceVariant = roles.muted.color,
    )
