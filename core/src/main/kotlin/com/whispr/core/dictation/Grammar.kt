package com.whispr.core.dictation

/**
 * Deterministic polish (port of `grammar.rs`): verb agreement, tense and contraction slips,
 * "their going" -> "they're going", "me and him was" -> "he and I were", "3pm" -> "3 p.m.",
 * comma-set-off fillers ("yeah,", "you know,", "I mean,") and repeated 2-4 word phrases, plus sentence
 * capitals. Every rule is narrow on purpose: when unsure it changes nothing.
 */
object Grammar {
    private val CONJ = setOf("and", "but", "because", "that", "when", "if", "so", "then", "or", "while", "since", "which", "where", "as", "after", "before", "once", "until", "how", "what", "though", "although")

    private val BASE = listOf(
        "tell", "go", "come", "want", "need", "like", "know", "think", "say", "take", "get", "make", "give", "work", "drain", "overheat", "meet", "send", "show", "look", "seem", "keep", "start", "stop", "run", "help", "use", "try", "ask", "call", "write", "read", "leave", "feel", "talk", "move", "live", "love", "hate", "wait", "play", "crash", "fail", "happen", "change", "turn", "open", "close", "return", "log", "load", "sound", "believe", "mean", "tend", "refuse", "forget", "decide", "prefer", "bring", "buy", "pay", "check", "update", "install",
    )
    private val PAST = mapOf(
        "go" to "went", "come" to "came", "tell" to "told", "take" to "took", "buy" to "bought", "send" to "sent", "give" to "gave", "meet" to "met", "write" to "wrote", "eat" to "ate", "find" to "found", "leave" to "left", "make" to "made", "get" to "got", "bring" to "brought", "see" to "saw",
    )
    private val SUBJECTS = setOf("i", "you", "he", "she", "we", "they")
    private val CONTRACTIONS = mapOf(
        "dont" to "don't", "doesnt" to "doesn't", "didnt" to "didn't", "cant" to "can't", "isnt" to "isn't", "arent" to "aren't", "wasnt" to "wasn't", "werent" to "weren't", "havent" to "haven't", "hasnt" to "hasn't", "hadnt" to "hadn't", "shouldnt" to "shouldn't", "couldnt" to "couldn't", "wouldnt" to "wouldn't", "im" to "I'm", "ive" to "I've", "youre" to "you're", "theyre" to "they're", "weve" to "we've", "youve" to "you've", "theyve" to "they've", "thats" to "that's", "whats" to "what's", "lets" to "let's",
    )
    private val NOT_VERB_ING = setOf("building", "meeting", "feeling", "wedding", "training", "booking", "saving", "savings", "morning", "evening", "ceiling", "clothing", "string", "thing", "things", "something", "anything", "everything", "king", "ring", "spring", "wing")
    private val SINGULAR_S = setOf("news", "series", "status", "bus", "business", "process", "access", "address", "class", "lens", "analysis", "focus", "progress", "bonus", "canvas", "gas", "this", "its", "his", "was", "has", "does", "always", "perhaps", "less", "plus", "chaos", "success", "campus", "virus", "census", "corpus", "atlas", "alias", "bias", "stats", "mathematics", "physics", "ios", "os", "pass", "kubernetes", "aws", "wi-fi")
    private val PUNCT_COMMA = charArrayOf(',', ';', ':')
    private val PUNCT_END = charArrayOf('.', '?', '!')

    private fun isWordChar(c: Char) = c.isLetterOrDigit() || c == '\''
    private fun core(w: String) = w.trim { !isWordChar(it) }.lowercase()
    private fun String.endsWithAny(cs: CharArray) = isNotEmpty() && last() in cs

    /** Replaces the word inside a token, keeping its punctuation and a leading capital. */
    private fun swap(token: String, new: String): String {
        val start = token.indexOfFirst(::isWordChar).let { if (it < 0) 0 else it }
        val end = token.indexOfLast(::isWordChar).let { if (it < 0) token.length else it + 1 }
        val cap = token.getOrNull(start)?.isUpperCase() == true
        val word = if (cap) new.replaceFirstChar { it.uppercaseChar() } else new
        return token.substring(0, start) + word + token.substring(maxOf(end, start))
    }

    private fun third(base: String): String = when {
        base == "go" || base == "do" -> base + "es"
        base.endsWith("ch") || base.endsWith("sh") || base.endsWith("s") || base.endsWith("x") || base.endsWith("z") -> base + "es"
        base.endsWith("y") && !base.endsWith("ay") && !base.endsWith("ey") && !base.endsWith("oy") -> base.dropLast(1) + "ies"
        else -> base + "s"
    }

    private fun baseOfThird(word: String): String? = BASE.firstOrNull { third(it) == word }

    private fun isPlainPlural(w: String) =
        w.length > 3 && w.endsWith("s") && !w.endsWith("ss") && !w.endsWith("us") && !w.endsWith("is") && !w.endsWith("ics") && !w.endsWith("ous") &&
            w !in SINGULAR_S && w.all { it in 'a'..'z' }

    private fun atClause(words: List<String>, i: Int) = i == 0 || core(words[i - 1]) in CONJ || words[i - 1].endsWithAny(charArrayOf(',', ';', ':', '.'))

    private fun fixSentence(words: MutableList<String>) {
        for (k in words.indices) {
            val c = core(words[k])
            val to = CONTRACTIONS[c]
            if (to != null) {
                if (c != "thats" && c != "whats" && c != "lets") words[k] = swap(words[k], to)
            } else if (c == "i") words[k] = swap(words[k], "I")
        }
        for (i in 0 until maxOf(0, words.size - 1)) {
            val c = core(words[i]); val n = core(words[i + 1])
            if (c == "their" && ((n.endsWith("ing") && n !in NOT_VERB_ING) || n in setOf("not", "always", "never", "here"))) words[i] = swap(words[i], "they're")
        }
        for (i in 0 until maxOf(0, words.size - 3)) {
            val starts = i == 0 || words[i - 1].endsWithAny(charArrayOf('.', ',', ';', '!', '?')) || core(words[i - 1]) in CONJ
            if (starts && core(words[i]) == "me" && core(words[i + 1]) == "and" && core(words[i + 2]) in setOf("him", "her", "them") &&
                core(words[i + 3]) in setOf("was", "were", "went", "are", "is", "have", "has")
            ) {
                words[i] = swap(words[i], when (core(words[i + 2])) { "him" -> "he"; "her" -> "she"; else -> "they" })
                words[i + 2] = "I"
                val v = core(words[i + 3])
                if (v == "was" || v == "is" || v == "has") words[i + 3] = swap(words[i + 3], when (v) { "was" -> "were"; "is" -> "are"; else -> "have" })
            }
        }
        val text = words.map(::core)
        val marker = text.any { it == "yesterday" || it == "ago" } ||
            text.zipWithNext().any { (a, b) -> a == "last" && b in setOf("week", "night", "month", "year", "time", "monday", "tuesday", "wednesday", "thursday", "friday", "weekend") }
        val future = text.any { it in setOf("tomorrow", "will", "would", "going", "gonna", "next", "should", "could", "can", "must") }
        val pastMarker = marker && !future

        var ifClause = false
        var hadFix = false
        for (i in words.indices) {
            val cur = core(words[i])
            val prev = if (i == 0) "" else core(words[i - 1])
            if (prev == "their" && cur in setOf("is", "are", "was", "were", "has", "have", "had") && (i == 1 || atClause(words, i - 1))) words[i - 1] = swap(words[i - 1], "there")
            if (cur == "if") ifClause = true
            if (ifClause && cur == "would" && i + 1 < words.size && core(words[i + 1]) == "have" && i > 0 && prev in SUBJECTS) {
                words[i] = swap(words[i], "had"); words[i + 1] = ""; hadFix = true
            } else if (hadFix && cur == "will" && i + 1 < words.size && core(words[i + 1]) == "have") {
                words[i] = swap(words[i], "would")
            }
            if (cur == "about" && prev in setOf("discuss", "discussed", "discussing", "discusses")) { words[i] = ""; continue }
            if (cur == "to" && prev == "please") { words[i] = ""; continue }
            if (i >= 2 && (cur == "is" || cur == "was") && core(words[i - 2]) == "the" && isPlainPlural(prev) && !words[i - 1].endsWithAny(charArrayOf(',', ';'))) {
                words[i] = swap(words[i], if (cur == "is") "are" else "were"); continue
            }
            if (i == 0) continue
            val subj = prev
            val plural = subj in setOf("we", "you", "they")
            val thirdP = subj == "he" || subj == "she" || (subj == "it" && i >= 2 && (core(words[i - 2]) in CONJ || words[i - 2].endsWithAny(PUNCT_COMMA)))
            val gate = i < 2 || core(words[i - 2]) in CONJ || words[i - 2].endsWithAny(charArrayOf(',', ';', ':', '.'))
            when {
                cur == "was" && plural -> words[i] = swap(words[i], "were")
                cur == "has" && (plural || subj == "i") -> words[i] = swap(words[i], "have")
                cur == "is" && subj == "i" -> words[i] = swap(words[i], "am")
                cur == "is" && plural -> words[i] = swap(words[i], "are")
                cur == "are" && (thirdP || subj == "i") -> words[i] = swap(words[i], if (subj == "i") "am" else "is")
                cur == "have" && thirdP && gate -> words[i] = swap(words[i], "has")
                cur == "don't" && thirdP -> words[i] = swap(words[i], "doesn't")
                cur == "seen" && subj in SUBJECTS -> words[i] = swap(words[i], "saw")
                cur !in setOf("was", "has", "is", "are", "have", "don't", "seen") && (plural || subj == "i") ->
                    if (subj in SUBJECTS) baseOfThird(cur)?.let { words[i] = swap(words[i], it) }
            }
            val cur2 = core(words[i])
            if (subj in SUBJECTS && pastMarker) {
                val direct = PAST[cur2]
                if (direct != null) { words[i] = swap(words[i], direct); continue }
                if (subj == "he" || subj == "she") {
                    val past = baseOfThird(cur2)?.let { PAST[it] }
                    if (past != null) { words[i] = swap(words[i], past); continue }
                }
            }
            if (thirdP && gate && cur2 in BASE) words[i] = swap(words[i], third(cur2))
        }
    }

    /** "10am" / "3:30pm." -> "10 a.m." / "3:30 p.m." */
    internal fun meridiem(token: String): String? {
        val lower = token.lowercase()
        val trimmed = lower.trimEnd('.', ',', ';', '?', '!')
        var tail = lower.substring(trimmed.length)
        for ((suffix, dotted) in listOf("am" to "a.m.", "pm" to "p.m.")) {
            if (!trimmed.endsWith(suffix)) continue
            val num = trimmed.removeSuffix(suffix)
            if (num.isNotEmpty() && num.all { it in '0'..'9' || it == ':' } && num[0] in '0'..'9') {
                if (tail.startsWith(".")) tail = tail.substring(1)
                return "$num $dotted$tail"
            }
        }
        return null
    }

    private fun endsSentence(w: String): Boolean {
        val l = w.lowercase()
        return w.endsWithAny(PUNCT_END) && !l.endsWith("p.m.") && !l.endsWith("a.m.")
    }

    /** Polishes text line by line (lists and paragraphs keep their layout). */
    fun polish(text: String): String = text.split('\n').joinToString("\n") { line ->
        val (marker, body) = splitMarker(line)
        val sentence = ArrayList<String>()
        val out = ArrayList<String>()
        for (w in declutter(body)) {
            sentence.add(meridiem(w) ?: w)
            if (endsSentence(w)) { fixSentence(sentence); out.addAll(sentence); sentence.clear() }
        }
        fixSentence(sentence); out.addAll(sentence)
        marker + out.filter { it.isNotEmpty() }.joinToString(" ")
    }

    /** Comma-set-off fillers and immediately repeated 2-4 word phrases. "I like, ..." keeps its verb. */
    internal fun declutter(body: String): List<String> {
        val words = CleanupRules.words(body)
        val out = ArrayList<String>()
        val verbLike = setOf("i", "you", "we", "they", "would", "do", "dont", "don't", "did", "really", "might", "could", "will", "to")
        var i = 0
        while (i < words.size) {
            val c = core(words[i])
            val prev = out.lastOrNull()?.let(::core).orEmpty()
            if (words[i].endsWith(",") && (c == "yeah" || (c == "like" && prev !in verbLike))) { i++; continue }
            if (i + 2 < words.size && words[i + 1].endsWith(",") && ((c == "you" && core(words[i + 1]) == "know") || (c == "i" && core(words[i + 1]) == "mean"))) { i += 2; continue }
            out.add(words[i]); i++
        }
        for (n in 4 downTo 2) {
            var j = 0
            while (j + 2 * n <= out.size) {
                val a = out.subList(j, j + n).map(::core)
                val b = out.subList(j + n, j + 2 * n).map(::core)
                if (a == b && !a.all { it == a[0] } && a.all { it.isNotEmpty() }) repeat(n) { out.removeAt(j) } else j++
            }
        }
        return out
    }

    /** Splits a list marker ("- ", "1. ") from the line. */
    internal fun splitMarker(line: String): Pair<String, String> {
        for (m in listOf("- ", "* ")) if (line.startsWith(m)) return m to line.substring(m.length)
        val digits = line.takeWhile { it in '0'..'9' }.length
        if (digits > 0 && line.startsWith(". ", digits)) return line.substring(0, digits + 2) to line.substring(digits + 2)
        return "" to line
    }

    /** Capitals at sentence starts and after list markers. */
    fun capitalise(text: String): String = text.split('\n').joinToString("\n") { line ->
        val (marker, body) = splitMarker(line)
        var start = true
        val words = CleanupRules.words(body).map { w ->
            var t = w
            if (start) {
                val i = t.indexOfFirst { it.isLetter() }
                if (i >= 0) t = t.substring(0, i) + t[i].uppercaseChar() + t.substring(i + 1)
            }
            val l = w.lowercase()
            start = w.endsWithAny(PUNCT_END) && !l.endsWith("a.m.") && !l.endsWith("p.m.") && !l.endsWith("e.g.") && !l.endsWith("i.e.")
            t
        }
        marker + words.joinToString(" ")
    }
}
