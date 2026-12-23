package com.crossdesk.android.ui

import com.crossdesk.android.ui.home.DeviceSearch
import com.crossdesk.android.viewer.Target
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import uniffi.crossdesk_ffi.CrossDeskCore
import uniffi.crossdesk_ffi.FfiException
import uniffi.crossdesk_ffi.Found
import uniffi.crossdesk_ffi.Words

/** Which page is open, and what is typed on the first one. */
class Navigation(
    private val core: CrossDeskCore,
    private val words: Words,
    private val connect: (Target) -> Unit,
) {
    private val _place = MutableStateFlow<Place>(Place.Home)
    val place: StateFlow<Place> = _place.asStateFlow()

    private val _search = MutableStateFlow(DeviceSearch())
    val search: StateFlow<DeviceSearch> = _search.asStateFlow()

    fun open(place: Place) {
        _place.value = place
        _search.value = DeviceSearch()
    }

    fun back() {
        placeBefore(_place.value)?.let(::open)
    }

    fun type(text: String) {
        _search.value = DeviceSearch(text)
    }

    /** Connects to what is typed, unless several devices have that name. */
    fun connectToTyped() {
        val typed = _search.value
        try {
            when (val found = core.find(typed.text)) {
                is Found.One -> connect(Target(found.id, found.name, found.platform))
                is Found.Several -> _search.value = typed.copy(sameName = found.ids, problem = words.severalFound)
            }
        } catch (error: FfiException) {
            _search.value = typed.copy(problem = error.message)
        }
    }
}
