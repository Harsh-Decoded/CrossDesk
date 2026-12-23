package com.crossdesk.android.ui.activity

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import com.crossdesk.android.ui.parts.Hint
import com.crossdesk.android.ui.parts.ListCard
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.Page
import com.crossdesk.android.ui.parts.RowWords
import com.crossdesk.android.ui.parts.Rows
import com.crossdesk.android.ui.parts.Section
import uniffi.crossdesk_ffi.ActivityLog

/** What happened on this phone, one group for each day. */
@Composable
fun ActivityPage(
    activity: ActivityLog,
    onBack: () -> Unit,
) {
    Page("Activity", onBack) {
        if (activity.rows.isEmpty()) {
            Rows { ListRow { RowWords("Nobody has connected yet", "Every visit is listed here, with its time and length.") } }
        }
        activity.rows.groupBy { it.day }.forEach { (day, rows) ->
            Section(day) {
                ListCard {
                    rows.forEach { row ->
                        ListRow {
                            RowWords(row.who, row.summary)
                            Column(horizontalAlignment = Alignment.End) {
                                Hint(row.time)
                                if (row.long.isNotEmpty()) Hint(row.long)
                            }
                        }
                    }
                }
            }
        }
    }
}
