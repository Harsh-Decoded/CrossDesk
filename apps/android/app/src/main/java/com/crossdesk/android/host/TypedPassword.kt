package com.crossdesk.android.host

/**
 * What a visitor typed into the password field that has the focus. Android shows only dots there, but one more
 * letter means writing the whole text again. It never leaves the memory, and nothing prints it.
 */
class TypedPassword<Field : Any> {
    private var field: Field? = null
    private var text = ""

    /** The [text] has been seen in the field, as dots. */
    private var isShown = false

    /**
     * The new text for [field], which shows [dots] now. Nothing, if it holds something that was not typed here:
     * nobody can read that, so writing would destroy it.
     */
    @Synchronized
    fun edit(
        field: Field,
        dots: String,
        change: (String) -> String,
    ): String? {
        if (field != this.field) {
            forget()
            if (dots.isNotEmpty()) return null
            this.field = field
        }
        // Apps empty the field after a wrong password. One that is only slow has never shown the text.
        if (dots.isEmpty() && isShown) text = ""
        isShown = dots.isNotEmpty()
        text = change(text)
        return text
    }

    /** The focus is on [now]. Android can say so late, when the first letter is already typed. */
    @Synchronized
    fun keepOnlyFor(now: Field?) {
        if (now != field) forget()
    }

    @Synchronized
    fun forget() {
        field = null
        text = ""
        isShown = false
    }
}
