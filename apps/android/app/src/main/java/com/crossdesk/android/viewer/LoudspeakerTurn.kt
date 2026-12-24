package com.crossdesk.android.viewer

import android.media.AudioManager

/**
 * Only one app at a time plays on a phone. Android says whose turn it is. [onLost] is called when another app
 * took over for good, for example because the person started their own music.
 */
class LoudspeakerTurn(
    private val onLost: () -> Unit,
) {
    @Volatile
    var isOurs = false
        private set

    /** Android's answer to [ask]. Android can tell a change before the answer is here, so that one waits. */
    @Synchronized
    fun take(ask: () -> Int) {
        val answer = ask()
        // Nothing plays during a call. The turn comes by itself after it.
        val comesLater = answer == AudioManager.AUDIOFOCUS_REQUEST_DELAYED
        isOurs = answer == AudioManager.AUDIOFOCUS_REQUEST_GRANTED
        check(isOurs || comesLater) { "Android does not let the app play now." }
    }

    fun changed(change: Int) {
        synchronized(this) {
            isOurs =
                when (change) {
                    AudioManager.AUDIOFOCUS_GAIN -> true
                    AudioManager.AUDIOFOCUS_LOSS, AudioManager.AUDIOFOCUS_LOSS_TRANSIENT -> false
                    // Something short, such as the voice of a map. Android makes us quieter for it.
                    else -> isOurs
                }
        }
        if (change == AudioManager.AUDIOFOCUS_LOSS) onLost()
    }
}
