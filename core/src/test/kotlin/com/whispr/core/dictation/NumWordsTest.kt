package com.whispr.core.dictation

import org.junit.Assert.assertEquals
import org.junit.Test

/** Same cases as `engine/src/numwords.rs`. */
class NumWordsTest {
    @Test fun cardinalsDigitRunsAndPricesAreValues() {
        assertEquals(listOf("23450"), NumWords.spokenValues("twenty three thousand four hundred and fifty people"))
        assertEquals(listOf("9", "99"), NumWords.spokenValues("it costs nine ninety nine"))
        assertEquals(listOf("9125550199", "9", "1", "2", "5", "5", "5", "1", "9", "9"), NumWords.spokenValues("call nine one two five five five oh one nine nine"))
        assertEquals(emptyList<String>(), NumWords.spokenValues("oh I see"))
    }
}
