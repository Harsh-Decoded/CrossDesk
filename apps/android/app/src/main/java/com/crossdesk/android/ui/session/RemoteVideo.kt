package com.crossdesk.android.ui.session

import android.graphics.SurfaceTexture
import android.view.Surface
import android.view.TextureView
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.viewinterop.AndroidView
import com.crossdesk.android.viewer.H264Decoder
import com.crossdesk.android.viewer.ViewerViewModel

/**
 * The remote screen, decoded by the hardware decoder. A TextureView (not a SurfaceView)
 * so the picture is clipped and moved like any other view while zooming.
 */
@Composable
fun RemoteVideo(
    viewModel: ViewerViewModel,
    modifier: Modifier,
) {
    val holder = remember { DecoderHolder(viewModel) }
    AndroidView(
        modifier = modifier,
        factory = { context -> TextureView(context).apply { surfaceTextureListener = holder } },
    )
    DisposableEffect(Unit) {
        onDispose { holder.release() }
    }
}

private class DecoderHolder(
    private val viewModel: ViewerViewModel,
) : TextureView.SurfaceTextureListener {
    private var decoder: H264Decoder? = null
    private var surface: Surface? = null

    override fun onSurfaceTextureAvailable(
        texture: SurfaceTexture,
        width: Int,
        height: Int,
    ) {
        val output = Surface(texture)
        val created = H264Decoder(output) { viewModel.requestKeyframe() }
        surface = output
        decoder = created
        viewModel.frameSink = created::decode
        viewModel.requestKeyframe()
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

    fun release() {
        viewModel.frameSink = null
        decoder?.release()
        decoder = null
        surface?.release()
        surface = null
    }
}
