package com.whispr.core.dictation

/** One thing said in a meeting: when it started (from the start of the meeting) and the cleaned words. */
data class MeetingLine(val startMs: Long, val text: String)

/**
 * A meeting written down by the phone's microphone, laid out as a note: the length first, then one paragraph per
 * stretch of talk, each with its time. Lines less than [JOIN_GAP_MS] apart are one paragraph (one person talking on).
 * Same clock format as the desktop app's meeting notes.
 */
object MeetingNotes {
    const val JOIN_GAP_MS = 2_500L

    fun clock(ms: Long): String {
        val s = ms / 1000
        return "%02d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60)
    }

    /** [ends] holds each line's end time, so a pause between lines can be measured. */
    fun body(lengthMs: Long, lines: List<MeetingLine>, ends: List<Long>): String {
        val sb = StringBuilder("Length ${clock(lengthMs)}")
        if (lines.isEmpty()) return sb.append("\n\nNothing was heard.").toString()
        lines.forEachIndexed { i, l ->
            if (i == 0 || l.startMs - ends[i - 1] > JOIN_GAP_MS) sb.append("\n\n").append(clock(l.startMs)).append("  ") else sb.append(' ')
            sb.append(l.text)
        }
        return sb.toString()
    }
}
