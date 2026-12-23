package com.crossdesk.android.ui.activity

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import com.crossdesk.android.ui.parts.Hint
import com.crossdesk.android.ui.parts.ListCard
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.LongPage
import com.crossdesk.android.ui.parts.RowWords
import com.crossdesk.android.ui.parts.Rows
import com.crossdesk.android.ui.parts.Section
import uniffi.crossdesk_ffi.ActivityLog
import uniffi.crossdesk_ffi.ActivityRow

/** What happened on this phone, one group for each day. The core tells up to 1000 lines. */
@Composable
fun ActivityPage(
    activity: ActivityLog,
    onBack: () -> Unit,
) {
    val days = remember(activity) { activity.rows.groupBy { it.day }.toList() }
    LongPage("Activity", onBack) {
        if (days.isEmpty()) item { NothingYet() }
        items(days) { (day, rows) -> Day(day, rows) }
    }
}

@Composable
private fun NothingYet() {
    Rows { ListRow { RowWords("Nobody has connected yet", "Every visit is listed here, with its time and length.") } }
}

@Composable
private fun Day(
    day: String,
    rows: List<ActivityRow>,
) {
    Section(day) {
        ListCard {
            rows.forEach { row -> ListRow(end = { TimeAndLength(row) }) { RowWords(row.who, row.summary) } }
        }
    }
}

@Composable
private fun TimeAndLength(row: ActivityRow) {
    Column(horizontalAlignment = Alignment.End) {
        Hint(row.time)
        if (row.long.isNotEmpty()) Hint(row.long)
    }
}
