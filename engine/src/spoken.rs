//! Things people say that are not text yet: "comma", "period", and self-corrections ("send it to Rahul no wait
//! Anjali"). Pure string rules, no model; used by the rules path and as a pre-pass for the model, where the
//! guardrail still judges the result against what this produced.

fn key(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'').to_lowercase()
}

fn ends_punct(w: &str) -> bool {
    w.ends_with([',', '.', '?', '!', ';', ':'])
}

/// "hi john comma thanks period" -> "hi john, thanks." A word after a determiner or in a set phrase is
/// left alone ("the comma splice", "a period of time", "grace period").
pub fn punct(raw: &str) -> String {
    const BEFORE: &[&str] = &["a", "the", "this", "that", "grace", "trial", "time", "same", "full", "last", "first", "one", "every", "each", "long", "short", "oxford", "serial", "that's", "of", "new", "my", "your", "our", "its", "their", "his", "her"];
    let words: Vec<&str> = raw.split_whitespace().collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let k = key(words[i]);
        let two = words.get(i + 1).map(|w| key(w)).unwrap_or_default();
        let (mark, used) = match (k.as_str(), two.as_str()) {
            ("comma", _) => (",", 1),
            ("period", _) => (".", 1),
            ("full", "stop") => (".", 2),
            ("question", "mark") => ("?", 2),
            ("exclamation", "mark" | "point") => ("!", 2),
            ("semicolon", _) => (";", 1),
            ("colon", _) if i > 0 => (":", 1),
            _ => ("", 0),
        };
        let prev = i.checked_sub(1).map(|p| key(words[p])).unwrap_or_default();
        let next = words.get(i + used).map(|w| key(w)).unwrap_or_default();
        let applies = used > 0
            && !out.is_empty()
            && !BEFORE.contains(&prev.as_str())
            && !(mark == "." && next == "of")
            && !(mark == "," && matches!(next.as_str(), "splice" | "separated"))
            && !(mark == "." && matches!(next.as_str(), "piece" | "drama" | "table" | "pain" | "cramps" | "end"));
        if !applies {
            out.push(words[i].to_string());
            i += 1;
            continue;
        }
        let last = out.last_mut().expect("non-empty");
        if !ends_punct(last) {
            last.push_str(mark);
        } else if mark != "," && !last.ends_with(['.', '?', '!']) {
            last.pop();
            last.push_str(mark);
        }
        i += used;
    }
    out.join(" ")
}

/// How a word groups for "friday no wait thursday" style swaps.
#[derive(PartialEq, Clone, Copy)]
enum Class {
    Day,
    Month,
    Number,
}

fn class_of(w: &str) -> Option<Class> {
    const DAYS: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "today", "tomorrow", "yesterday"];
    const MONTHS: &[&str] = &["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
    const NUMBERS: &[&str] = &[
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty",
        "ninety", "hundred", "thousand", "million",
    ];
    if DAYS.contains(&w) {
        Some(Class::Day)
    } else if MONTHS.contains(&w) {
        Some(Class::Month)
    } else if NUMBERS.contains(&w) || (!w.is_empty() && w.chars().all(|c| c.is_ascii_digit())) {
        Some(Class::Number)
    } else {
        None
    }
}

/// The cue words at `i` ("no wait", "scratch that", "i mean", ...): (words used, strong). A strong cue is
/// never ordinary speech; a weak one ("actually", "i mean", "make that") counts only when it is plain which
/// words it replaces (see `replaced_from`).
fn cue(k: &[String], i: usize) -> Option<(usize, bool)> {
    let w = |j: usize| k.get(i + j).map(String::as_str).unwrap_or("");
    // "no wait make that thursday": the cue may carry a second one
    let tail = |n: usize| match (w(n), w(n + 1)) {
        ("make", "that") | ("i", "mean" | "meant") => n + 2,
        _ => n,
    };
    match (w(0), w(1)) {
        ("no" | "wait", "wait" | "sorry" | "actually" | "no") if w(0) != w(1) => Some((tail(2), true)),
        ("no" | "sorry", "i") if matches!(w(2), "mean" | "meant") => Some((3, true)),
        ("scratch", "that") | ("or", "rather") => Some((2, true)),
        ("i", "mean" | "meant") | ("make", "that") => Some((2, false)),
        ("actually", _) => Some((1, false)),
        _ => None,
    }
}

/// Resolves spoken corrections: "send it to rahul no wait send it to anjali" -> "send it to anjali",
/// "the answer is forty two no sorry forty three" -> "the answer is forty three". Only acts when the
/// replaced words can be pinned down (the same day/month/number, or the sentence restarting from a word
/// said a moment ago); otherwise the text is left exactly as spoken, apart from a strong cue itself.
pub fn selfcorrect(raw: &str) -> String {
    let mut words: Vec<String> = raw.split_whitespace().map(String::from).collect();
    'scan: for _ in 0..8 {
        let keys: Vec<String> = words.iter().map(|w| key(w)).collect();
        for c in 1..keys.len() {
            let Some((len, strong)) = cue(&keys, c) else { continue };
            if c + len >= keys.len() {
                continue; // nothing follows the cue
            }
            // the correction belongs to the clause it interrupts
            let clause_start = (0..c).rev().find(|&j| words[j].ends_with(['.', '?', '!'])).map_or(0, |j| j + 1);
            if let Some(from) = replaced_from(&keys[clause_start..c], &keys[c + len..], strong) {
                words.drain(clause_start + from..c + len);
                continue 'scan;
            }
            if strong {
                words.drain(c..c + len);
                continue 'scan;
            }
        }
        break;
    }
    words.join(" ")
}

/// Where in `pre` the replaced words begin, if they can be pinned down.
fn replaced_from(pre: &[String], r: &[String], strong: bool) -> Option<usize> {
    const TRIVIAL: &[&str] = &["the", "a", "an", "and", "of", "is", "it", "i", "we", "you", "to"];
    let first = r.first()?;
    // 1. the same kind of thing: monday -> tuesday, forty two -> forty three
    if let Some(class) = class_of(first) {
        if let Some(end) = pre.iter().rposition(|w| class_of(w) == Some(class)) {
            let mut start = end;
            while class == Class::Number && start > 0 && class_of(&pre[start - 1]) == Some(class) {
                start -= 1;
            }
            // words between the replaced thing and the cue must be repeated ("four pm no sorry five pm")
            let tail = &pre[end + 1..];
            let r_tail: Vec<&String> = r.iter().skip_while(|w| class_of(w) == Some(class)).collect();
            if tail.len() <= r_tail.len() && tail.iter().zip(&r_tail).all(|(a, b)| a == *b) {
                return Some(start);
            }
        }
        if !strong {
            return None;
        }
    }
    // 2. the sentence restarts: "send it to rahul no wait send it to anjali"
    if (!strong && (r.len() < 2 || TRIVIAL.contains(&first.as_str()))) || (r.len() < 2 && TRIVIAL.contains(&first.as_str())) {
        return None;
    }
    (pre.len().saturating_sub(6)..pre.len()).rev().find(|&j| pre[j] == *first)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spoken_punctuation() {
        assert_eq!(punct("hi john comma i checked it period thanks"), "hi john, i checked it. thanks");
        assert_eq!(punct("is it ready question mark"), "is it ready?");
        assert_eq!(punct("the grace period ends friday"), "the grace period ends friday");
        assert_eq!(punct("a period of time"), "a period of time");
        assert_eq!(punct("period"), "period");
    }

    #[test]
    fn self_corrections() {
        for (said, want) in [
            ("send it to rahul no wait send it to anjali", "send it to anjali"),
            ("i need to send the report by friday no wait make that thursday", "i need to send the report by thursday"),
            ("the answer is forty two no sorry forty three", "the answer is forty three"),
            ("we should go with option b i mean option c", "we should go with option c"),
            ("meet me at the cafe no actually at the office", "meet me at the office"),
            ("call john no sorry call james about the invoice", "call james about the invoice"),
            ("the meeting is on monday scratch that tuesday at noon", "the meeting is on tuesday at noon"),
            ("the meeting is at four no actually five o clock", "the meeting is at five o clock"),
            ("the meeting is on wednesday actually thursday at two", "the meeting is on thursday at two"),
            ("i will be there at five no sorry six pm sharp", "i will be there at six pm sharp"),
            ("send the file to anjali no wait to priya by end of day", "send the file to priya by end of day"),
        ] {
            assert_eq!(selfcorrect(said), want, "{said}");
        }
        // ordinary speech is not touched
        for same in ["i actually like it", "no wait", "i mean it", "that is what i mean to say", "he said no and left", "make that happen"] {
            assert_eq!(selfcorrect(same), same);
        }
    }
}
