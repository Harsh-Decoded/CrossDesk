package com.crossdesk.android.host

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class TypedPasswordTest {
    private val typed = TypedPassword<String>()

    /** What the field really holds. Android tells only how long that is. */
    private var content = ""

    private fun type(
        letters: String,
        field: String = "password",
    ) = letters.forEach { letter -> change(field) { it + letter } }

    private fun change(
        field: String = "password",
        change: (String) -> String,
    ) {
        typed.edit(field, "•".repeat(content.length), change)?.let { content = it }
    }

    @Test
    fun letterAfterLetterMakesTheWholePassword() {
        type("abcd")
        change(change = ::withoutLastCharacter)
        type("é")

        assertEquals("abcé", content)
    }

    @Test
    fun whatSomebodyElseTypedIsNotDestroyed() {
        content = "secret"
        type("x")
        change(change = ::withoutLastCharacter)

        assertEquals("secret", content)
    }

    @Test
    fun whatSomebodyElseTypedAfterTheFirstLettersIsNotDestroyed() {
        type("abc")
        content = "correct horse"
        type("d")
        change(change = ::withoutLastCharacter)

        assertEquals("correct horse", content)
    }

    @Test
    fun aFieldThatTheAppEmptiedStartsAgain() {
        type("wrong")
        content = ""
        type("right")

        assertEquals("right", content)
    }

    @Test
    fun anAppThatShowsTheTextLateLosesNothing() {
        assertEquals("a", typed.edit("password", "") { it + "a" })
        assertEquals("ab", typed.edit("password", "") { it + "b" })
        assertEquals("abc", typed.edit("password", "•") { it + "c" })
    }

    @Test
    fun backspacesInAFieldThatIsOneStepLateRemoveTheRightLetters() {
        var before = ""

        fun late(change: (String) -> String) {
            val written = typed.edit("password", "•".repeat(before.length), change)
            before = content
            content = checkNotNull(written)
        }
        "secret1".forEach { letter -> late { it + letter } }
        repeat(3) { late(::withoutLastCharacter) }
        "XY".forEach { letter -> late { it + letter } }

        assertEquals("secrXY", content)
    }

    @Test
    fun itIsForgottenWithTheFocus() {
        type("abc")
        typed.keepOnlyFor("password")
        type("d")
        assertEquals("abcd", content)

        typed.keepOnlyFor(null)
        assertNull(typed.edit("password", "••••") { it + "e" })
    }

    @Test
    fun anotherFieldHasItsOwnText() {
        type("abc")
        content = ""
        type("x", field = "repeated password")

        assertEquals("x", content)
    }

    @Test
    fun itIsNeverPrinted() {
        type("abc")

        assertFalse("abc" in typed.toString())
    }
}
