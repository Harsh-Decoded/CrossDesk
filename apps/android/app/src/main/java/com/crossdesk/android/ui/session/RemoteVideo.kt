package com.crossdesk.android.ui.session

import android.graphics.SurfaceTexture
import android.view.Surface
import android.view.TextureView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import com.crossdesk.android.viewer.H264Decoder
import com.crossdesk.android.viewer.LiveSession

/**
 * The remote screen, decoded by the hardware decoder. A TextureView (not a SurfaceView)
 * so the picture is clipped and moved like any other view while zooming.
 */
@Composable
fun RemoteVideo(
    session: LiveSession,
    modifier: Modifier,
) {
    val holder = remember(session) { DecoderHolder(session) }
    val size by session.pictures.size.collectAsState()
    // A view belongs to one session: the next one gets its own.
    key(session) {
        AndroidView(
            modifier = modifier,
            factory = { context -> TextureView(context).apply { surfaceTextureListener = holder } },
            // Whoever only watches does not touch the phone, and Android would switch the screen off.
            update = { it.keepScreenOn = size != null },
        )
    }
    DisposableEffect(holder) {
        onDispose { holder.release() }
    }
}

private class DecoderHolder(
    private val session: LiveSession,
) : TextureView.SurfaceTextureListener {
    private var decoder: H264Decoder? = null
    private var surface: Surface? = null

    override fun onSurfaceTextureAvailable(
        texture: SurfaceTexture,
        width: Int,
        height: Int,
    ) {
        val output = Surface(texture)
        val created = H264Decoder(output) { session.requestKeyframe() }
        surface = output
        decoder = created
        session.pictures.screen = created::decode
        session.requestKeyframe()
    }

    override fun onSurfaceTextureSizeChanged(
        texture: SurfaceTexture,
        width: Int,
        height: Int,
    ) = Unit

    override fun onSurfaceTextureDestroyed(texture: SurfaceTexture): Boolean {
        release()
        return true
    }

    override fun onSurfaceTextureUpdated(texture: SurfaceTexture) = Unit

    /** Called twice. The second time, a new view may already show the pictures. */
    fun release() {
        val mine = decoder ?: return
        session.pictures.screen = null
        mine.release()
        decoder = null
        surface?.release()
        surface = null
    }
}
