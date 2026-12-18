package com.whispr.core.dictation

/**
 * Spoken numbers as values, so the guardrail can compare what was said with what was written (port of
 * `engine/src/numwords.rs` `spoken_values`). Cardinals ("twenty three thousand four hundred and fifty"),
 * "nine ninety nine" as 9 and 99, "oh"/"zero" digit runs. Ordinals are ignored.
 */
object NumWords {
    private enum class Kind { Unit, Teen, Tens, Hundred, Scale }

    private val UNITS = listOf("one", "two", "three", "four", "five", "six", "seven", "eight", "nine")
    private val TEENS = listOf("ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen")
    private val TENS = listOf("twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety")

    private fun token(w: String): Pair<Kind, Long>? {
        UNITS.indexOf(w).takeIf { it >= 0 }?.let { return Kind.Unit to it + 1L }
        TEENS.indexOf(w).takeIf { it >= 0 }?.let { return Kind.Teen to it + 10L }
        TENS.indexOf(w).takeIf { it >= 0 }?.let { return Kind.Tens to (it + 2L) * 10 }
        return when (w) {
            "hundred" -> Kind.Hundred to 100L
            "thousand" -> Kind.Scale to 1_000L
            "million" -> Kind.Scale to 1_000_000L
            "billion" -> Kind.Scale to 1_000_000_000L
            else -> null
        }
    }

    private fun digit(w: String): Char? = when (w) {
        "zero", "oh" -> '0'
        else -> token(w)?.takeIf { it.first == Kind.Unit }?.let { '0' + it.second.toInt() }
    }

    /** Every number in [text] as a plain digit string: "twenty three" -> "23"; 3+ single digit words also joined. */
    fun spokenValues(text: String): List<String> {
        val words = CleanupRules.words(text).map { w -> buildString { w.codePoints().forEach { if (CleanupRules.isAlphanumeric(it)) appendCodePoint(it) } }.lowercase() }
        val out = ArrayList<String>()
        var i = 0
        while (i < words.size) {
            var j = i
            val run = StringBuilder()
            while (j < words.size) { val d = digit(words[j]) ?: break; run.append(d); j++ }
            if (run.length >= 3 && (i until j).any { words[it] != "oh" && words[it] != "zero" }) out.add(run.toString())
            i = maxOf(j, i + 1)
        }
        i = 0
        while (i < words.size) {
            val first = token(words[i])
            if (first == null) { if (words[i] == "zero") out.add("0"); i++; continue }
            var total = 0L; var cur = 0L; var last = first.first; var lastScale = Long.MAX_VALUE
            var j = i
            var kind = first.first; var value = first.second
            while (true) {
                val ok = j == i || when {
                    (last == Kind.Hundred || last == Kind.Scale) && kind in SMALL -> true
                    last == Kind.Tens && kind == Kind.Unit -> true
                    last in SMALL && kind == Kind.Hundred -> cur < 100
                    (last in SMALL || last == Kind.Hundred) && kind == Kind.Scale -> value < lastScale
                    else -> false
                }
                if (!ok) break
                when (kind) {
                    Kind.Unit, Kind.Teen, Kind.Tens -> cur += value
                    Kind.Hundred -> cur = maxOf(cur, 1) * 100
                    Kind.Scale -> { total += maxOf(cur, 1) * value; cur = 0; lastScale = value }
                }
                last = kind
                j++
                // "and" joins "hundred"/"thousand" to what follows ("four hundred and fifty")
                var k = j
                if (k < words.size && words[k] == "and" && (last == Kind.Hundred || last == Kind.Scale)) k++
                val next = words.getOrNull(k)?.let(::token) ?: break
                if (k > j && next.first !in SMALL) break
                j = k
                kind = next.first; value = next.second
            }
            out.add((total + cur).toString())
            i = j
        }
        return out
    }

    private val SMALL = setOf(Kind.Unit, Kind.Teen, Kind.Tens)
}
