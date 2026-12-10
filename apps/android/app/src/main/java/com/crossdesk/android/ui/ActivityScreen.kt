package com.crossdesk.android.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.text.font.FontWeight
import uniffi.crossdesk_ffi.FfiAuditRecord

/** Every connection to this phone and every security change, newest first. */
@Composable
fun ActivityScreen(records: List<FfiAuditRecord>?) {
    Page(title = "Activity") {
        Hint(
            "Every connection to this phone and every security change is recorded here. " +
                "Clipboard contents, file contents and passwords are never logged.",
        )
        if (records == null) return@Page
        SectionCard("Recent activity") {
            if (records.isEmpty()) Hint("Nothing has happened yet.")
            records.forEachIndexed { index, record ->
                if (index > 0) HorizontalDivider()
                Column {
                    Text(record.title, fontWeight = FontWeight.SemiBold)
                    Hint(listOfNotNull(dateTime(record.unixTime), record.deviceId).joinToString(" · "))
                    Text(record.detail)
                }
            }
        }
    }
}
