package com.crossdesk.android.ui.parts

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow

/** Compose tells Android about changes ten times a second. */
private const val UNTIL_ANDROID_KNOWS_MS = 500L

/**
 * A screen reader says [news], one after the other. Nobody sees it.
 *
 * Android only tells it about a change in a place that was there before. So this place always stays, above every sheet, and is
 * empty in between: then the same words are a change, too.
 */
@Composable
fun SpokenNews(news: Flow<String>) {
    var words by remember(news) { mutableStateOf("") }
    LaunchedEffect(news) {
        news.collect {
            delay(UNTIL_ANDROID_KNOWS_MS)
            words = it
            delay(UNTIL_ANDROID_KNOWS_MS)
            words = ""
        }
    }
    Box(
        // Android leaves out what has no size.
        Modifier.size(1.dp).semantics {
            liveRegion = LiveRegionMode.Polite
            if (words.isNotEmpty()) contentDescription = words
        },
    )
}
