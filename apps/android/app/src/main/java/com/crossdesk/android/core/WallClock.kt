package com.crossdesk.android.core

import uniffi.crossdesk_ffi.LocalTime
import uniffi.crossdesk_ffi.PhoneClock
import java.time.Instant
import java.time.ZoneId

/** The clock of the phone, in the time zone that is set now. */
object WallClock : PhoneClock {
    override fun now(): ULong = Instant.now().epochSecond.toULong()

    override fun local(unixTime: ULong): LocalTime {
        // Far beyond any real time there is no date, and this must not throw.
        val seconds = unixTime.coerceAtMost(LAST_SECOND).toLong()
        val time = Instant.ofEpochSecond(seconds).atZone(ZoneId.systemDefault())
        return LocalTime(
            year = time.year,
            month = time.monthValue.toUByte(),
            day = time.dayOfMonth.toUByte(),
            hour = time.hour.toUByte(),
            minute = time.minute.toUByte(),
        )
    }

    /** The end of the year 9999. */
    private const val LAST_SECOND = 253_402_300_799uL
}
