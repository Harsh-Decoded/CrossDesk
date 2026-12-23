package com.crossdesk.android.core

import android.content.Context
import android.content.SharedPreferences

/** The few choices that only this app knows. The core keeps everything else. */
fun phonePreferences(context: Context): SharedPreferences = context.getSharedPreferences("crossdesk_preferences", Context.MODE_PRIVATE)
