package com.whispr.core.dictation

/**
 * The pure, deterministic part of Voicio's post-dictation cleanup (port of `cleanup.rs`; the
 * llama.cpp `Cleaner` is not ported). [ruleClean] is the fallback cleanup; [guardrail] decides
 * whether a model's rewrite may replace the spoken text. Accuracy beats polish: never invent words.
 */
object CleanupRules {
    private val FILLERS = setOf("um", "umm", "uh", "uhh", "uhm", "erm", "er", "hmm", "mm", "mhm", "ah")

    /** Words that are real when doubled ("had had", "very very", "bye bye"), so never stutters. */
    private val LEGIT_REPEATS = setOf("had", "that", "very", "bye", "no", "so", "well", "really", "many", "far")

    private val NUMBER_WORDS = setOf(
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven",
        "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen",
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety", "hundred",
        "thousand", "million", "billion", "first", "second", "third", "half", "quarter", "dozen",
        "point", "percent",
    )

    private val NEGATIONS = setOf("not", "never", "cannot", "without", "nobody", "nothing")

    /**
     * Drops filler words and immediate stutters ("the the"), keeps everything else verbatim,
     * collapses whitespace to single spaces and upper-cases the first letter.
     */
    fun ruleClean(raw: String): String {
        val out = ArrayList<String>()
        for (word in words(raw)) {
            val n = normalize(word)
            if (n in FILLERS) continue
            val prev = out.lastOrNull()
            if (prev != null && n.isNotEmpty() && normalize(prev) == n && n !in LEGIT_REPEATS) continue
            out.add(word)
        }
        val text = out.joinToString(" ")
        if (text.isEmpty()) return text
        val first = text.codePointAt(0)
        if (!Character.isLowerCase(first)) return text
        val width = Character.charCount(first)
        return String(Character.toChars(first)).uppercase() + text.substring(width)
    }

    /**
     * Accepts [output] only if it does not add content that was never spoken in [input]. Deletions
     * are fine (fillers, self-corrections); formatting like "forty two" -> "42" is fine.
     * Rejected when: too short (< 50 % of the content words), negation count changed, spoken digits
     * lost or unspoken digits invented, or more than 2 (and > 10 %) invented words.
     */
    fun guardrail(input: String, output: String): Boolean {
        if (!shapeOk(input, output)) return false
        val spoken = words(input).map(::normalize).toSet()
        val content = words(ruleClean(input)).map(::normalize).filter { it.isNotEmpty() }
        val written = words(output).map(::normalize).filter { it.isNotEmpty() }
        if (content.isEmpty()) return written.isEmpty()
        // Writing numbers or an address ("john dot smith at example dot com" -> an address) or resolving a
        // self-correction legitimately shortens the text, so allow much shorter output when it is formatted.
        val formatted = output.any { it in '0'..'9' || it == '@' || it == '$' || it == '%' }
        if (written.size * 10 < content.size * (if (formatted) 1 else 5)) return false
        if (!formatted && droppedContent(input, content, written) > content.size / DROP_ALLOWANCE_DIV + 1) return false
        // "not"/"never"/"n't" flipping is the worst thing a cleanup can do: the counts must match.
        if (negations(input) != negations(output)) return false
        if (!numbersConsistent(input, output)) return false
        // Words a rewrite may legitimately add: "gonna" -> "going to", "its" -> "it's", "dont" -> "don't".
        val known = spoken.map { it.replace("'", "") }.toMutableSet()
        for ((from, to) in EXPANSIONS) if (from in spoken) known += to
        val invented = written.count { w ->
            w.codePointCount(0, w.length) >= 4 &&
                w.none { it in '0'..'9' } &&
                w !in spoken &&
                w.replace("'", "") !in known &&
                !(w.contains('\'') && w.substringBefore('\'').let { stem -> stem in known || (stem + w.substringAfterLast('\'')) in known }) &&
                // Allow inflections/expansions formatting produces ("going" from "gonna").
                spoken.none { s -> commonPrefix(w, s) >= 3 }
        }
        return invented <= 2 && invented * 10 <= maxOf(written.size, 10)
    }

    private val EXPANSIONS = listOf(
        "gonna" to "going", "wanna" to "want", "gotta" to "have", "kinda" to "kind", "sorta" to "sort",
        "lemme" to "let", "gimme" to "give", "dunno" to "know", "cause" to "because", "alot" to "lot",
    )

    /** Things a model does that are never cleanup: thinking tags, a chatty label, quotes, or the answer said twice. */
    private fun shapeOk(raw: String, cleaned: String): Boolean {
        val lower = cleaned.trimStart().lowercase()
        if ("<think" in lower || "</think" in lower) return false
        // Speech never carries quotation marks: a model that adds them is inventing.
        if (cleaned.any { it == '"' || it == '\u201c' || it == '\u201d' }) return false
        if (listOf("cleaned", "output:", "here is", "here's", "sure,", "sure!", "transcript:").any { lower.startsWith(it) }) {
            // unless the speaker really began that way
            if (!raw.trimStart().lowercase().startsWith(words(lower).firstOrNull() ?: "")) return false
        }
        // The second half repeats the first ("It works. It works."), unless the speaker said it twice.
        val w = words(cleaned).map(::normalize).filter { it.isNotEmpty() }
        if (w.size >= 12 && w.size % 2 == 0 && w.subList(0, w.size / 2) == w.subList(w.size / 2, w.size)) {
            val s = words(raw).map(::normalize).filter { it.isNotEmpty() }
            return s.size >= w.size && s.size / 2 > 0 && s.subList(0, s.size / 2) == s.subList(s.size / 2, s.size)
        }
        return true
    }

    /** Correction cues: a speaker who says one of these may legitimately lose a whole clause. */
    private val CORRECTION_CUES = setOf("sorry", "wait", "actually", "scratch", "rather", "meant", "mean")
    /** One lost content word is tolerated per this many content words (plus one). */
    private const val DROP_ALLOWANCE_DIV = 8
    /** Words a cleanup may drop without losing meaning. */
    private val DISCOURSE = setOf(
        "like", "know", "just", "basically", "actually", "literally", "well", "okay", "right", "kinda", "sort", "mean", "really", "very",
        "also", "then", "yeah", "yes", "honestly", "gonna", "wanna", "gotta", "dont", "and", "but", "that", "this", "with", "the", "dot",
        "point", "dollars", "dollar", "cents", "percent", "comma",
    )

    /** Spoken content words (4+ letters) missing from [written]; a correction cue ("no wait") excuses any loss. */
    private fun droppedContent(raw: String, content: List<String>, written: List<String>): Int {
        if (words(raw).map(::normalize).any { it in CORRECTION_CUES }) return 0
        val kept = written.map { it.replace("'", "") }.toSet()
        return content.map { it.replace("'", "") }
            .filter { it.codePointCount(0, it.length) >= 4 && it !in FILLERS && it !in DISCOURSE && it !in NUMBER_WORDS }
            .count { w -> w !in kept && kept.none { commonPrefix(w, it) >= 3 } }
    }

    /** Contractions with the apostrophe dropped (speech-to-text often does that). */
    private val NEGATED = setOf(
        "dont", "doesnt", "didnt", "cant", "wont", "isnt", "arent", "wasnt", "werent", "havent", "hasnt", "hadnt",
        "shouldnt", "couldnt", "wouldnt", "mustnt", "neednt", "aint",
    )

    private fun commonPrefix(a: String, b: String): Int {
        val x = a.codePoints().toArray()
        val y = b.codePoints().toArray()
        var n = 0
        while (n < x.size && n < y.size && x[n] == y[n]) n++
        return n
    }

    internal fun negations(text: String): Int =
        words(text).map(::normalize).count { w ->
            val bare = w.replace("'", "") // "dont" and "don't" are the same word
            w in NEGATIONS || bare in NEGATED || w.endsWith("n't")
        }

    /** Words that mean a number but that the value parser leaves alone: when spoken, written numbers are only checked for presence. */
    private val LOOSE_NUMBER_WORDS = setOf("first", "second", "third", "half", "quarter", "dozen", "point", "percent")

    /**
     * Numbers in the output must have been spoken, as digits or number words, with the same VALUE;
     * digits that were spoken as digits must survive.
     */
    internal fun numbersConsistent(raw: String, cleaned: String): Boolean {
        val spoken = digitRuns(raw)
        val written = digitRuns(cleaned)
        if (spoken.any { it !in written }) return false
        val values = NumWords.spokenValues(raw)
        val loose = words(raw).map(::normalize).any { it in LOOSE_NUMBER_WORDS }
        if (written.isEmpty() || loose) return written.isEmpty() || spoken.isNotEmpty() || values.isNotEmpty() || loose
        fun known(d: String) = spoken.any { it.replace(".", "").replace(",", "") == d } ||
            values.any { v -> v == d || (v.length >= 3 && d.length >= 3 && d in v) } ||
            // "nine ninety nine" -> 9.99, "twenty twenty six" -> 2026: neighbouring values written together
            values.indices.any { i -> (i + 2..minOf(i + 3, values.size)).any { j -> values.subList(i, j).joinToString("") == d } }
        return written.all { known(it.replace(".", "").replace(",", "")) }
    }

    /** "23,450" is one number; "9.99" keeps its digits in order. */
    private fun digitRuns(t: String): List<String> {
        val out = ArrayList<String>()
        val cur = StringBuilder()
        for (i in t.indices) {
            val c = t[i]
            val joins = (c == ',' || c == '.') && cur.isNotEmpty() && t.getOrNull(i + 1)?.let { it in '0'..'9' } == true
            if (c in '0'..'9') cur.append(c) else if (!joins && cur.isNotEmpty()) { out.add(cur.toString()); cur.clear() }
        }
        if (cur.isNotEmpty()) out.add(cur.toString())
        return out
    }

    /** Keeps letters, digits and apostrophes, lower-cased (Rust: `is_alphanumeric() || '\''`). */
    internal fun normalize(word: String): String {
        val sb = StringBuilder()
        word.codePoints().forEach { cp ->
            if (isAlphanumeric(cp) || cp == '\''.code) sb.appendCodePoint(cp)
        }
        return sb.toString().lowercase()
    }

    internal fun isAlphanumeric(cp: Int): Boolean =
        Character.isAlphabetic(cp) || when (Character.getType(cp).toByte()) {
            Character.DECIMAL_DIGIT_NUMBER, Character.LETTER_NUMBER, Character.OTHER_NUMBER -> true
            else -> false
        }

    /** Splits on Unicode White_Space like Rust's `split_whitespace`. */
    internal fun words(text: String): List<String> {
        val result = ArrayList<String>()
        var start = -1
        for (i in text.indices) {
            if (isWhite(text[i])) {
                if (start >= 0) { result.add(text.substring(start, i)); start = -1 }
            } else if (start < 0) {
                start = i
            }
        }
        if (start >= 0) result.add(text.substring(start))
        return result
    }

    internal fun isWhite(c: Char): Boolean =
        c in '\t'..'\r' || c == '\u0085' || Character.isSpaceChar(c)
}
