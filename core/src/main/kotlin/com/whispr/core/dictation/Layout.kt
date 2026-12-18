package com.whispr.core.dictation

/**
 * Lays a whole dictation out as a list or an e-mail when the speaker clearly dictated one (the desktop's
 * `Structure::Auto` detection in `style.rs`, `looks_enumerated` / `looks_like_email`, plus the layout the
 * desktop leaves to its model). Pure; returns the text unchanged when unsure.
 */
object Layout {
    private fun key(w: String) = w.trim { !it.isLetterOrDigit() }.lowercase()
    private fun keys(text: String) = CleanupRules.words(text).map(::key).filter { it.isNotEmpty() }

    private val SIGNOFFS = setOf("regards", "sincerely", "cheers", "thanks", "yours", "faithfully")
    private val GREETINGS = setOf("dear", "hi", "hello", "hey")

    /** "dear maria ... regards john": a greeting first and a sign-off last. */
    fun looksLikeEmail(w: List<String>): Boolean {
        if (w.size < 12) return false
        val greeting = w[0] in GREETINGS && w.size > 2
        val tail = w.takeLast(5)
        val signoff = tail.any { it in SIGNOFFS } || tail.zipWithNext().any { (a, b) -> (a == "thank" && b == "you") || (a == "best" && b == "wishes") }
        return greeting && signoff
    }

    /** First/second/third, "one ... two ... three" after a list-like word, or "bullet points". */
    fun looksEnumerated(w: List<String>): Boolean {
        val lead = setOf("the", "a", "our", "my", "that", "this")
        fun has(x: String) = w.withIndex().any { (i, v) -> v == x && (i == 0 || w[i - 1] !in lead) }
        val ordinals = listOf("first", "second", "third", "fourth").count(::has)
        if (has("first") && has("second") && ordinals >= 2 && (has("third") || has("finally") || has("lastly") || has("next"))) return true
        val a = w.indexOf("one"); val b = w.indexOf("two"); val c = w.indexOf("three")
        if (a >= 0 && b > a && c > b && b - a >= 2 && c - b >= 2 && w.any { it in setOf("items", "steps", "points", "tasks", "things", "list", "agenda", "numbers") }) return true
        return w.zipWithNext().any { (p, q) -> p == "bullet" && (q == "point" || q == "points" || q == "list") }
    }

    /** Applies list or e-mail layout to a single-block dictation. */
    fun apply(text: String): String {
        if (text.contains('\n')) return text
        val w = keys(text)
        if (looksLikeEmail(w)) email(text)?.let { return it }
        if (looksEnumerated(w)) { numbered(text)?.let { return it } }
        return asList(text) ?: text
    }

    /** "Dear maria, body... Regards, John" -> "Dear Maria,\n\nBody...\n\nRegards,\nJohn". */
    internal fun email(text: String): String? {
        val words = CleanupRules.words(text)
        if (words.size < 5) return null
        val nameEnd = 2 // greeting word + one name word
        // sign-off: the last sign-off word within the final 6 words, with any modifier before it
        val from = maxOf(nameEnd + 1, words.size - 6)
        var at = -1
        for (i in from until words.size) {
            val k = key(words[i])
            val two = key(words.getOrNull(i + 1) ?: "")
            if (k in SIGNOFFS || (k == "thank" && two == "you") || (k == "best" && two == "wishes")) { at = i; break }
        }
        if (at < 0) return null
        var open = at
        while (open > nameEnd + 1 && key(words[open - 1]) in setOf("kind", "best", "warm", "warmest", "many", "with", "all")) open--
        val len = if (key(words[at]) in setOf("thank", "best")) 2 else 1
        val closeEnd = at + len
        val clean = { s: String -> s.trim().trimEnd(',', '.', ';', ':') }
        val greeting = words.subList(0, nameEnd).joinToString(" ").let { clean(it).replaceFirstChar(Char::uppercaseChar) }
            .split(' ').joinToString(" ") { it.replaceFirstChar(Char::uppercaseChar) } + ","
        val body = words.subList(nameEnd, open).joinToString(" ").trim().trimStart(',').trim()
        if (body.isEmpty()) return null
        val closing = words.subList(open, closeEnd).joinToString(" ").let { clean(it).replaceFirstChar(Char::uppercaseChar) } + ","
        val name = words.subList(closeEnd, words.size).joinToString(" ") { it.replaceFirstChar(Char::uppercaseChar) }.let(clean)
        return buildString {
            append(greeting).append("\n\n").append(body.replaceFirstChar(Char::uppercaseChar).let { if (it.last() in ".!?") it else "$it." }).append("\n\n").append(closing)
            if (name.isNotEmpty()) append('\n').append(name)
        }
    }

    private val NUMBER_MARKS = listOf("one", "two", "three", "four", "five")

    /** Ordinals (first/second/third, finally/lastly) or "one ... two ... three" -> a numbered list. */
    internal fun numbered(text: String): String? {
        val words = CleanupRules.words(text)
        ordinalWithClosers(words)?.let { return it }
        val marks = ArrayList<Int>()
        var next = 0
        for ((i, v) in words.withIndex()) if (next < NUMBER_MARKS.size && key(v) == NUMBER_MARKS[next] && i > 0) { marks.add(i); next++ }
        if (marks.size < 3) return null
        val items = marks.indices.map { k -> words.subList(marks[k] + 1, marks.getOrNull(k + 1) ?: words.size).joinToString(" ").trim().trimEnd(',', ';', '.').trimStart(',', ' ') }
        if (items.any { it.isEmpty() }) return null
        val lead = words.subList(0, marks[0]).joinToString(" ").trim().trimEnd(',', '.', ':', ';')
        val list = items.mapIndexed { k, s -> "${k + 1}. ${s.replaceFirstChar(Char::uppercaseChar)}" }.joinToString("\n")
        return if (lead.isEmpty()) list else "$lead:\n$list"
    }

    private fun ordinalWithClosers(words: List<String>): String? {
        val firstAt = words.indexOfFirst { key(it) in setOf("first", "firstly") }
        if (firstAt < 0) return null
        val starts = ArrayList<Int>()
        var next = 0
        val seq = listOf(setOf("first", "firstly"), setOf("second", "secondly"), setOf("third", "thirdly"), setOf("fourth", "fourthly"))
        for (i in firstAt until words.size) {
            val k = key(words[i])
            if (next < seq.size && k in seq[next]) { starts.add(i); next++ }
            else if (starts.size >= 2 && k in setOf("finally", "lastly", "next")) starts.add(i)
        }
        if (starts.size < 3) return null
        val items = starts.indices.map { j -> words.subList(starts[j] + 1, starts.getOrNull(j + 1) ?: words.size).joinToString(" ").trim().trimEnd(',', ';', '.').trimStart(',', ' ') }
        if (items.any { it.isEmpty() }) return null
        val lead = words.subList(0, firstAt).joinToString(" ").trim().trimEnd(',', '.', ':', ';')
        val list = items.mapIndexed { k, s -> "${k + 1}. ${s.replaceFirstChar(Char::uppercaseChar)}" }.joinToString("\n")
        return if (lead.isEmpty()) list else "$lead:\n$list"
    }

    private val AS_LIST = Regex("[,.]?\\s*\\b(?:as a (?:bullet )?list|in bullet points|as bullet points)\\b[.,]?\\s*$", RegexOption.IGNORE_CASE)

    /** "buy milk, eggs and bread as a list" -> "- Milk\n- Eggs\n- Bread" (explicit request, 3+ items). */
    internal fun asList(text: String): String? {
        val m = AS_LIST.find(text) ?: return null
        val body = text.substring(0, m.range.first).trim()
        val colon = body.indexOf(':')
        val (lead, rest) = if (colon >= 0) body.substring(0, colon).trim() to body.substring(colon + 1) else "" to body
        val items = rest.split(Regex(",\\s*(?:and\\s+)?|\\s+and\\s+")).map { it.trim().trimEnd('.') }.filter { it.isNotEmpty() }
        if (items.size < 3) return null
        val list = items.joinToString("\n") { "- " + it.replaceFirstChar(Char::uppercaseChar) }
        return if (lead.isEmpty()) list else "$lead:\n$list"
    }
}
