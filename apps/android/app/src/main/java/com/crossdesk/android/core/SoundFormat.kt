package com.crossdesk.android.core

import android.media.AudioFormat

/** What the core gives and takes: 48 000 samples a second for each ear, 16 bits each. */
object SoundFormat {
    const val RATE = 48_000
    const val ENCODING = AudioFormat.ENCODING_PCM_16BIT

    /** Two samples of two bytes. */
    private const val BYTES_OF_BOTH_EARS = 4
    private const val MILLIS_PER_SECOND = 1000

    /** [channels] differs between recording and playing. */
    fun with(channels: Int): AudioFormat =
        AudioFormat
            .Builder()
            .setSampleRate(RATE)
            .setEncoding(ENCODING)
            .setChannelMask(channels)
            .build()

    fun bytesFor(millis: Int) = RATE / MILLIS_PER_SECOND * millis * BYTES_OF_BOTH_EARS
}
