package com.crossdesk.android.ui.parts

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.IntrinsicMeasurable
import androidx.compose.ui.layout.IntrinsicMeasureScope
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.LayoutModifier
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.MeasureResult
import androidx.compose.ui.layout.MeasureScope
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private val SPACE_ABOVE = 8.dp

/**
 * [words] with [end] at the end of the same line. In very large text there may be too little room
 * for a whole word beside [end]. Then [end] goes below.
 */
@Composable
fun BesideOrBelow(
    gap: Dp,
    words: @Composable () -> Unit,
    end: @Composable () -> Unit,
    modifier: Modifier = Modifier,
) {
    Layout(
        content = {
            Box { words() }
            Box { end() }
        },
        modifier = modifier,
    ) { (wordsPart, endPart), constraints ->
        val loose = constraints.copy(minWidth = 0, minHeight = 0)
        val endPlace = endPart.measure(loose)
        val left = constraints.maxWidth - endPlace.width - gap.roundToPx()
        if (wordsPart.minIntrinsicWidth(Constraints.Infinity) <= left) {
            beside(wordsPart.measure(loose.copy(maxWidth = left)), endPlace, constraints.maxWidth)
        } else {
            below(wordsPart.measure(loose), endPlace, constraints.maxWidth)
        }
    }
}

/** For the part of the words that ends with "…" if it is too long. It needs no room for a whole word, and file names are one. */
fun Modifier.mayBeCutOff(): Modifier = then(MayBeCutOff)

private object MayBeCutOff : LayoutModifier {
    override fun MeasureScope.measure(
        measurable: Measurable,
        constraints: Constraints,
    ): MeasureResult {
        val place = measurable.measure(constraints)
        return layout(place.width, place.height) { place.placeRelative(0, 0) }
    }

    override fun IntrinsicMeasureScope.minIntrinsicWidth(
        measurable: IntrinsicMeasurable,
        height: Int,
    ) = 0
}

private fun MeasureScope.beside(
    words: Placeable,
    end: Placeable,
    width: Int,
): MeasureResult {
    val height = maxOf(words.height, end.height)
    return layout(width, height) {
        words.placeRelative(0, Alignment.CenterVertically.align(words.height, height))
        end.placeRelative(width - end.width, Alignment.CenterVertically.align(end.height, height))
    }
}

private fun MeasureScope.below(
    words: Placeable,
    end: Placeable,
    width: Int,
): MeasureResult {
    val top = words.height + SPACE_ABOVE.roundToPx()
    return layout(width, top + end.height) {
        words.placeRelative(0, 0)
        end.placeRelative(width - end.width, top)
    }
}
