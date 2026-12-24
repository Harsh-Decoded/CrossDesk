package com.crossdesk.android.ui.people

import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.crossdesk.android.look.Lamp
import com.crossdesk.android.look.LocalLook
import com.crossdesk.android.ui.LocalPhone
import com.crossdesk.android.ui.parts.AboutLine
import com.crossdesk.android.ui.parts.AppButton
import com.crossdesk.android.ui.parts.ButtonKind
import com.crossdesk.android.ui.parts.ListRow
import com.crossdesk.android.ui.parts.NoticeRows
import com.crossdesk.android.ui.parts.Page
import com.crossdesk.android.ui.parts.Problem
import com.crossdesk.android.ui.parts.RowValue
import com.crossdesk.android.ui.parts.RowWords
import com.crossdesk.android.ui.parts.Rows
import com.crossdesk.android.ui.parts.Section
import com.crossdesk.android.ui.parts.SwitchRow
import uniffi.crossdesk_ffi.Person
import uniffi.crossdesk_ffi.Right

/** Someone who is connected to this phone now, and what they can do. */
@Composable
fun PersonPage(
    person: Person,
    problem: String?,
    onBack: () -> Unit,
    onAllow: (Right, Boolean) -> Unit,
    onEnd: () -> Unit,
) {
    val brand = LocalLook.current.brand
    val words = brand.words
    val phone = LocalPhone.current
    val rights = person.rights
    Page(person.name, onBack) {
        AboutLine(person.platform, Lamp.LIVE, person.about)
        Section("What it can do now") {
            Rows {
                ListRow {
                    RowWords("See this screen")
                    RowValue("Always")
                }
                if (person.canHear) SwitchRow(words.mayHear, rights.hear, { onAllow(Right.HEAR, it) })
                SwitchRow(words.mayControl, rights.control, { onAllow(Right.CONTROL, it) })
                SwitchRow(words.mayClipboard, rights.clipboard, { onAllow(Right.CLIPBOARD, it) })
                SwitchRow(words.mayFiles, rights.files, { onAllow(Right.FILES, it) })
            }
            if (problem != null) Problem(problem)
        }
        if (rights.control && !person.controls) NoticeRows(brand.hints.onlyWatching, phone::openAccessibilitySettings)
        AppButton("End session", onEnd, Modifier.fillMaxWidth(), ButtonKind.MAIN)
    }
}
