package com.crossdesk.android.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.crossdesk.android.ui.home.Company
import com.crossdesk.android.ui.parts.InFrame
import com.crossdesk.android.ui.parts.LocalRoom
import com.crossdesk.android.ui.parts.PageContent

/** All there is to show when the core cannot start. */
@Composable
fun StartProblemPage(message: String) {
    val room = LocalRoom.current
    Column(Modifier.fillMaxSize()) {
        InFrame {
            Company(Modifier.padding(room.sides(top = room.top, bottom = 12.dp)).padding(start = 16.dp))
        }
        PageContent { Text(message, Modifier.padding(horizontal = 16.dp)) }
    }
}
