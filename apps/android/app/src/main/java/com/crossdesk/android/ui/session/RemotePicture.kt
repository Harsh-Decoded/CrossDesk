package com.crossdesk.android.ui.session

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.viewer.InputMode
import com.crossdesk.android.viewer.LiveSession
import com.crossdesk.android.viewer.PictureSize
import com.crossdesk.android.viewer.Viewport
import kotlin.math.roundToInt

/** What is around the picture: neither the colour of the brand nor of the other device. */
private val AROUND_THE_PICTURE = Color(0xFF26292B)

/** Draws the pictures of a session. */
typealias VideoView = @Composable (session: LiveSession, modifier: Modifier) -> Unit

/** The screen of the other device. Touches on it go there. */
@Composable
fun RemotePicture(
    live: LiveSession,
    canControl: Boolean,
    video: VideoView,
    modifier: Modifier = Modifier,
) {
    val view by live.input.state.collectAsState()
    val picture by live.pictures.size.collectAsState()
    val hasPicture = picture != null
    var space by remember { mutableStateOf(IntSize.Zero) }
    // Held upright, a computer is too wide to read, so only a part of it is shown.
    val startZoomedIn = !LocalRoom.current.isSideways && !live.remote.isPhone

    LaunchedEffect(space, picture, startZoomedIn) {
        val size = picture ?: return@LaunchedEffect
        if (space != IntSize.Zero) {
            live.input.layOut(PictureSize(space.width.toFloat(), space.height.toFloat()), size, startZoomedIn)
        }
    }
    Box(
        modifier =
            modifier
                .background(AROUND_THE_PICTURE)
                // A phone has round corners, so its picture keeps a distance.
                .padding(vertical = if (live.remote.isPhone) 12.dp else 0.dp)
                .clipToBounds()
                .onSizeChanged { space = it }
                .semantics { contentDescription = "The screen of ${live.remote.name}" }
                // Without a picture nobody knows what a touch would hit.
                .pointerInput(live, canControl && hasPicture) {
                    if (canControl && hasPicture) remoteGestures(live.input) else viewOnlyGestures(live.input)
                },
    ) {
        video(live, Modifier.placedBy(view.viewport))
        val hasPointer = canControl && !live.remote.isPhone && view.mode == InputMode.MOUSE
        if (hasPointer && hasPicture) CursorOverlay(view.viewport.remoteToView(view.cursor))
    }
}

/** Fitted, then zoomed and moved. It may be larger than the space for it: the rest is cut off. */
private fun Modifier.placedBy(viewport: Viewport): Modifier {
    val picture = viewport.picture
    val left = (picture.left * viewport.zoom + viewport.offsetX).roundToInt()
    val top = (picture.top * viewport.zoom + viewport.offsetY).roundToInt()
    val width = (picture.width * viewport.zoom).roundToInt().coerceAtLeast(1)
    val height = (picture.height * viewport.zoom).roundToInt().coerceAtLeast(1)
    return layout { measurable, constraints ->
        val placeable = measurable.measure(Constraints.fixed(width, height))
        layout(constraints.maxWidth, constraints.maxHeight) { placeable.place(left, top) }
    }
}
