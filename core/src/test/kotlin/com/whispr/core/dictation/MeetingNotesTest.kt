package com.whispr.core.dictation

import org.junit.Test
import org.junit.Assert.assertEquals

class MeetingNotesTest {
    @Test
    fun linesCloseTogetherShareAParagraphAndEachParagraphHasItsTime() {
        val lines = listOf(MeetingLine(3_000, "Shall we start?"), MeetingLine(5_200, "Yes."), MeetingLine(65_000, "Next item."))
        assertEquals(
            "Length 01:02:05\n\n00:00:03  Shall we start? Yes.\n\n00:01:05  Next item.",
            MeetingNotes.body(3_725_000, lines, listOf(4_500, 6_000, 66_000)),
        )
    }

    @Test
    fun anEmptyMeetingSaysSo() = assertEquals("Length 00:00:09\n\nNothing was heard.", MeetingNotes.body(9_000, emptyList(), emptyList()))
}
