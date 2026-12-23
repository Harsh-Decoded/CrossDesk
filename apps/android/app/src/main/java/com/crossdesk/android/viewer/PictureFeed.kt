package com.crossdesk.android.viewer

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.crossdesk_ffi.FfiFrame

/** Hands the pictures of the other device to whatever draws them now. */
class PictureFeed {
    private val _size = MutableStateFlow<PictureSize?>(null)

    /** Nothing, until the first picture is here. */
    val size: StateFlow<PictureSize?> = _size.asStateFlow()

    /** Gets every picture. It must not throw, because the core calls it. */
    @Volatile var screen: ((FfiFrame) -> Unit)? = null

    fun show(frame: FfiFrame) {
        _size.value = PictureSize(frame.width.toFloat(), frame.height.toFloat())
        screen?.invoke(frame)
    }
}
