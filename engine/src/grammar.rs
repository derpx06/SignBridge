//! Deterministic polish run after the model (and on rule-only dictations): fixes the verb agreement,
//! tense and contraction slips that a 0.6B model leaves in, and capitalises casual text. Every rule
//! is narrow on purpose: when unsure it changes nothing, because a wrong "fix" is worse than a miss.

const CONJ: &[&str] = &["and", "but", "because", "that", "when", "if", "so", "then", "or", "while", "since", "which", "where", "as", "after", "before", "once", "until", "how", "what", "though", "although"];

/// Verbs whose third-person form is regular enough to build with -s/-es (he tell -> he tells).
const BASE: &[&str] = &[
    "tell", "go", "come", "want", "need", "like", "know", "think", "say", "take", "get", "make", "give", "work", "drain", "overheat", "meet", "send", "show", "look", "seem", "keep", "start", "stop", "run", "help", "use", "try", "ask", "call", "write", "read", "leave", "feel", "talk", "move", "live", "love", "hate", "wait", "play", "crash", "fail", "happen", "change", "turn", "open", "close", "return", "send", "log", "load", "sound", "believe", "mean", "tend", "refuse", "forget", "decide", "prefer", "ask", "bring", "buy", "pay", "check", "update", "install",
];

/// Irregular verbs: base, past.
const PAST: &[(&str, &str)] = &[
    ("go", "went"), ("come", "came"), ("tell", "told"), ("take", "took"), ("buy", "bought"), ("send", "sent"), ("give", "gave"), ("meet", "met"), ("write", "wrote"), ("eat", "ate"), ("find", "found"), ("leave", "left"), ("make", "made"), ("get", "got"), ("bring", "brought"), ("see", "saw"),
];

const SUBJECTS: &[&str] = &["i", "you", "he", "she", "we", "they"];

fn core(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'').to_lowercase()
}

/// Replaces the word inside a token, keeping its punctuation and a leading capital.
fn swap(token: &str, new: &str) -> String {
    let start = token.find(|c: char| c.is_alphanumeric() || c == '\'').unwrap_or(0);
    let end = token.rfind(|c: char| c.is_alphanumeric() || c == '\'').map_or(token.len(), |i| i + token[i..].chars().next().map_or(1, char::len_utf8));
    let cap = token[start..].chars().next().is_some_and(char::is_uppercase);
    let mut word = new.to_string();
    if cap {
        word = word[..1].to_uppercase() + &word[1..];
    }
    format!("{}{}{}", &token[..start], word, &token[end..])
}

fn third(base: &str) -> String {
    if base == "go" || base == "do" {
        return format!("{base}es");
    }
    if base.ends_with("ch") || base.ends_with("sh") || base.ends_with('s') || base.ends_with('x') || base.ends_with('z') {
        return format!("{base}es");
    }
    if base.ends_with('y') && !base.ends_with("ay") && !base.ends_with("ey") && !base.ends_with("oy") {
        return format!("{}ies", &base[..base.len() - 1]);
    }
    format!("{base}s")
}

fn base_of_third(word: &str) -> Option<String> {
    BASE.iter().find(|b| third(b) == word).map(|b| (*b).to_string())
}

const CONTRACTIONS: &[(&str, &str)] = &[
    ("dont", "don't"), ("doesnt", "doesn't"), ("didnt", "didn't"), ("cant", "can't"), ("isnt", "isn't"), ("arent", "aren't"), ("wasnt", "wasn't"), ("werent", "weren't"), ("havent", "haven't"), ("hasnt", "hasn't"), ("hadnt", "hadn't"), ("shouldnt", "shouldn't"), ("couldnt", "couldn't"), ("wouldnt", "wouldn't"), ("im", "I'm"), ("ive", "I've"), ("youre", "you're"), ("theyre", "they're"), ("weve", "we've"), ("youve", "you've"), ("theyve", "they've"), ("thats", "that's"), ("whats", "what's"), ("lets", "let's"), ("hes", "he's"), ("shes", "she's"), ("theres", "there's"), ("heres", "here's"), ("whos", "who's"), ("hows", "how's"), ("wouldve", "would've"), ("couldve", "could've"), ("shouldve", "should've"), ("youll", "you'll"), ("theyll", "they'll"), ("itll", "it'll"), ("thatll", "that'll"), ("wont", "won't"),
];

/// Fixes one sentence's worth of words in place.
fn fix_sentence(words: &mut [String]) {
    // contractions the speech model spelled without the apostrophe
    for w in words.iter_mut() {
        let c = core(w);
        if let Some((_, to)) = CONTRACTIONS.iter().find(|(from, _)| *from == c) {
            // "lets"/"thats" are ambiguous in other readings; only fix them when clearly a sentence word
            if !matches!(c.as_str(), "lets" | "its") {
                *w = swap(w, to);
            }
        } else if c == "i" {
            *w = swap(w, "I");
        }
    }
    // "lets go" -> "let's go"; "its not" -> "it's not" (only where the possessive cannot fit)
    for i in 0..words.len().saturating_sub(1) {
        let (c, n) = (core(&words[i]), core(&words[i + 1]));
        if c == "lets" && matches!(n.as_str(), "go" | "do" | "get" | "see" | "try" | "make" | "start" | "move" | "talk" | "take" | "look" | "check" | "just" | "not" | "be" | "meet" | "keep" | "begin" | "figure" | "think" | "say" | "continue" | "wait" | "stop") {
            words[i] = swap(&words[i], "let's");
        } else if c == "its" && matches!(n.as_str(), "a" | "an" | "the" | "not" | "been" | "going" | "ready" | "done" | "fine" | "okay" | "just" | "so" | "very" | "really" | "too" | "also" | "still" | "always" | "never" | "late" | "early" | "possible" | "true" | "good" | "bad" | "great" | "important" | "like" | "about" | "my" | "your" | "our" | "their" | "his" | "her") {
            words[i] = swap(&words[i], "it's");
        }
    }
    // "should of" -> "should have"
    for i in 1..words.len() {
        if core(&words[i]) == "of" && matches!(core(&words[i - 1]).as_str(), "should" | "could" | "would" | "must" | "might") {
            words[i] = swap(&words[i], "have");
        }
    }
    // "your welcome" -> "you're welcome"; "more then" -> "more than"; "to much" -> "too much" (only where the other reading cannot fit)
    for i in 0..words.len().saturating_sub(1) {
        let (c, n) = (core(&words[i]), core(&words[i + 1]));
        if c == "your" && matches!(n.as_str(), "welcome" | "going" | "not" | "ready" | "right" | "doing" | "being" | "correct" | "wrong" | "late" | "always" | "never" | "gonna") {
            words[i] = swap(&words[i], "you're");
        } else if c == "then" && i > 0 && matches!(core(&words[i - 1]).as_str(), "more" | "less" | "better" | "worse" | "rather" | "other" | "bigger" | "faster" | "smaller" | "higher" | "lower" | "greater" | "larger" | "easier" | "harder" | "longer" | "slower") {
            words[i] = swap(&words[i], "than");
        } else if c == "to" && matches!(n.as_str(), "much") && !matches!(core(words.get(i + 2).map(String::as_str).unwrap_or("")).as_str(), "of") {
            words[i] = swap(&words[i], "too");
        }
    }
    // regularised past tenses and other common slips
    for w in words.iter_mut() {
        let fixed = match core(w).as_str() {
            "buyed" => "bought", "goed" => "went", "runned" => "ran", "comed" => "came", "teached" => "taught", "thinked" => "thought",
            "bringed" => "brought", "writed" => "wrote", "eated" => "ate", "taked" => "took", "gived" => "gave", "maked" => "made",
            "getted" => "got", "knowed" => "knew", "speaked" => "spoke", "catched" => "caught", "telled" => "told", "sended" => "sent",
            "alot" => "a lot", "irregardless" => "regardless", "supposably" => "supposedly",
            _ => continue,
        };
        *w = swap(w, fixed);
    }
    // "their going" -> "they're going" (only before an -ing verb / "not" / "always", where a possessive cannot fit)
    for i in 0..words.len().saturating_sub(1) {
        let (c, n) = (core(&words[i]), core(&words[i + 1]));
        if c == "their" && (n.ends_with("ing") && !matches!(n.as_str(), "building" | "meeting" | "feeling" | "wedding" | "training" | "booking" | "saving" | "savings" | "morning" | "evening" | "ceiling" | "clothing" | "string" | "thing" | "things" | "something" | "anything" | "everything" | "king" | "ring" | "spring" | "wing") || matches!(n.as_str(), "not" | "always" | "never" | "here")) {
            words[i] = swap(&words[i], "they're");
        }
    }
    // "me and him was late" -> "he and I were late" (subject position at a clause start, before a past/present verb)
    for i in 0..words.len().saturating_sub(3) {
        let starts = i == 0 || words[i - 1].ends_with(['.', ',', ';', '!', '?']) || CONJ.contains(&core(&words[i - 1]).as_str());
        if starts && core(&words[i]) == "me" && core(&words[i + 1]) == "and" && matches!(core(&words[i + 2]).as_str(), "him" | "her" | "them") && matches!(core(&words[i + 3]).as_str(), "was" | "were" | "went" | "are" | "is" | "have" | "has" | "goes" | "go" | "want" | "wants" | "need" | "needs" | "got" | "had" | "did" | "does" | "do" | "will" | "can" | "could" | "would" | "like" | "likes") {
            let who = match core(&words[i + 2]).as_str() { "him" => "he", "her" => "she", _ => "they" };
            words[i] = swap(&words[i], who);
            words[i + 2] = "I".to_string();
            let v = core(&words[i + 3]);
            if matches!(v.as_str(), "was" | "is" | "has" | "goes" | "wants" | "needs" | "does" | "likes") {
                words[i + 3] = swap(&words[i + 3], match v.as_str() { "was" => "were", "is" => "are", "has" => "have", "goes" => "go", "wants" => "want", "needs" => "need", "does" => "do", _ => "like" });
            }
        }
    }
    let past_marker = {
        let text: Vec<String> = words.iter().map(|w| core(w)).collect();
        let marker = text.iter().any(|w| w == "yesterday" || w == "ago") || text.windows(2).any(|p| p[0] == "last" && matches!(p[1].as_str(), "week" | "night" | "month" | "year" | "time" | "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "weekend"));
        let future = text.iter().any(|w| matches!(w.as_str(), "tomorrow" | "will" | "would" | "going" | "gonna" | "next" | "should" | "could" | "can" | "must"));
        marker && !future
    };
    let mut if_clause = false;
    let mut had_fix = false;
    for i in 0..words.len() {
        let cur = core(&words[i]);
        let prev = if i == 0 { String::new() } else { core(&words[i - 1]) };
        let subj_before = if i == 0 { None } else { Some(prev.as_str()) };
        // "their is" -> "there is"
        if prev == "their" && matches!(cur.as_str(), "is" | "are" | "was" | "were" | "has" | "have" | "had") && (i == 1 || at_clause_for(words, i - 1)) {
            words[i - 1] = swap(&words[i - 1], "there");
        }
        // "if I would have known" -> "if I had known"
        if cur == "if" {
            if_clause = true;
        }
        if if_clause && cur == "would" && i + 1 < words.len() && core(&words[i + 1]) == "have" && i > 0 && SUBJECTS.contains(&prev.as_str()) {
            words[i] = swap(&words[i], "had");
            words[i + 1] = String::new();
            had_fix = true;
        } else if had_fix && cur == "will" && i + 1 < words.len() && core(&words[i + 1]) == "have" {
            words[i] = swap(&words[i], "would");
        }
        // "discuss about the budget" -> "discuss the budget"; "please to check" -> "please check"
        if cur == "about" && matches!(prev.as_str(), "discuss" | "discussed" | "discussing" | "discusses") {
            words[i] = String::new();
            continue;
        }
        if cur == "to" && prev == "please" {
            words[i] = String::new();
            continue;
        }
        // "the customers is" -> "the customers are" (plural noun with a singular verb; only unambiguous plurals)
        if i >= 2 && matches!(cur.as_str(), "is" | "was") && core(&words[i - 2]) == "the" && is_plain_plural(&prev) && !words[i - 1].ends_with([',', ';']) {
            words[i] = swap(&words[i], if cur == "is" { "are" } else { "were" });
            continue;
        }
        let Some(subj) = subj_before else { continue };
        let plural = matches!(subj, "we" | "you" | "they");
        let third_p = matches!(subj, "he" | "she") || (subj == "it" && i >= 2 && (CONJ.contains(&core(&words[i - 2]).as_str()) || words[i - 2].ends_with([',', ';', ':'])));
        let gate = i < 2 || CONJ.contains(&core(&words[i - 2]).as_str()) || words[i - 2].ends_with([',', ';', ':', '.']);
        match cur.as_str() {
            "was" if plural => words[i] = swap(&words[i], "were"),
            "has" if plural || subj == "i" => words[i] = swap(&words[i], "have"),
            "is" if subj == "i" => words[i] = swap(&words[i], "am"),
            "is" if plural => words[i] = swap(&words[i], "are"),
            "are" if third_p || subj == "i" => words[i] = swap(&words[i], if subj == "i" { "am" } else { "is" }),
            "have" if third_p && gate => words[i] = swap(&words[i], "has"),
            "don't" if third_p => words[i] = swap(&words[i], "doesn't"),
            "seen" if SUBJECTS.contains(&subj) && !matches!(subj, "") => words[i] = swap(&words[i], "saw"),
            w if plural || subj == "i" => {
                if SUBJECTS.contains(&subj) {
                    if let Some(b) = base_of_third(w) {
                        // "we meets" -> "we meet"; not a noun reading: "we need updates" never follows a bare subject
                        words[i] = swap(&words[i], &b);
                    }
                }
            }
            _ => {}
        }
        // after the (possibly fixed) agreement: tense and 3rd-person -s
        let cur2 = core(&words[i]);
        if SUBJECTS.contains(&subj) && past_marker {
            if let Some((_, past)) = PAST.iter().find(|(b, _)| *b == cur2) {
                words[i] = swap(&words[i], past);
                continue;
            }
            if matches!(subj, "he" | "she") {
                if let Some(b) = base_of_third(&cur2) {
                    if let Some((_, past)) = PAST.iter().find(|(pb, _)| *pb == b) {
                        words[i] = swap(&words[i], past);
                        continue;
                    }
                }
            }
        }
        if third_p && gate && BASE.contains(&cur2.as_str()) {
            words[i] = swap(&words[i], &third(&cur2));
        }
    }
}

/// A noun that is surely plural: ends in -s but not in -ss/-us/-is/-ics/-ous and is not a known singular -s word.
fn is_plain_plural(w: &str) -> bool {
    const SINGULAR: &[&str] = &["news", "series", "status", "bus", "business", "process", "access", "address", "class", "lens", "analysis", "focus", "progress", "bonus", "canvas", "gas", "this", "its", "his", "was", "has", "does", "always", "perhaps", "less", "plus", "chaos", "success", "campus", "virus", "census", "corpus", "atlas", "alias", "bias", "stats", "mathematics", "physics", "ios", "os", "pass", "kubernetes", "aws", "wi-fi"];
    w.len() > 3 && w.ends_with('s') && !w.ends_with("ss") && !w.ends_with("us") && !w.ends_with("is") && !w.ends_with("ics") && !w.ends_with("ous") && !SINGULAR.contains(&w) && w.chars().all(|c| c.is_ascii_lowercase())
}

fn at_clause_for(words: &[String], i: usize) -> bool {
    i == 0 || CONJ.contains(&core(&words[i - 1]).as_str()) || words[i - 1].ends_with([',', ';', ':', '.'])
}

/// "10am" / "3:30pm" -> "10 a.m." / "3:30 p.m."
fn meridiem(token: &str) -> Option<String> {
    let lower = token.to_lowercase();
    let trimmed = lower.trim_end_matches(['.', ',', ';', '?', '!']);
    let tail = &lower[trimmed.len()..];
    for (suffix, dotted) in [("am", "a.m."), ("pm", "p.m.")] {
        if let Some(num) = trimmed.strip_suffix(suffix) {
            if !num.is_empty() && num.chars().all(|c| c.is_ascii_digit() || c == ':') && num.chars().next().is_some_and(|c| c.is_ascii_digit()) {
                // the sentence period is shared with the one in "p.m."
                let tail = tail.strip_prefix('.').unwrap_or(tail);
                return Some(format!("{num} {dotted}{tail}"));
            }
        }
    }
    None
}

/// Polishes text line by line (lists and paragraphs keep their layout), then fixes a few agreement slips.
pub fn polish(text: &str) -> String {
    agree(&polish_lines(text))
}

fn polish_lines(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let (marker, body) = split_marker(line);
            let mut sentence: Vec<String> = Vec::new();
            let mut out: Vec<String> = Vec::new();
            for w in declutter(body) {
                let w = w.as_str();
                sentence.push(meridiem(w).unwrap_or_else(|| w.to_string()));
                if w.ends_with(['.', '?', '!']) && !w.to_lowercase().ends_with("p.m.") && !w.to_lowercase().ends_with("a.m.") {
                    fix_sentence(&mut sentence);
                    out.append(&mut sentence);
                }
            }
            fix_sentence(&mut sentence);
            out.append(&mut sentence);
            format!("{marker}{}", out.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}


/// Speech clutter the model leaves in rambling dictation: comma-set-off fillers ("yeah,", "like,", "you know,",
/// "I mean,") and an immediately repeated phrase ("a like a like"). Narrow on purpose: "I like, ..." keeps its verb.
fn declutter(body: &str) -> Vec<String> {
    let words: Vec<&str> = body.split_whitespace().collect();
    let mut out: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let c = core(words[i]);
        let prev = out.last().map(|p| core(p)).unwrap_or_default();
        let comma = words[i].ends_with(',');
        let verb_like = matches!(prev.as_str(), "i" | "you" | "we" | "they" | "would" | "do" | "dont" | "don't" | "did" | "really" | "might" | "could" | "will" | "to");
        if comma && (c == "yeah" || (c == "like" && !verb_like)) {
            i += 1;
            continue;
        }
        if i + 1 < words.len() && words[i + 1].ends_with(',') && ((c == "you" && core(words[i + 1]) == "know") || (c == "i" && core(words[i + 1]) == "mean")) && i + 2 < words.len() {
            i += 2;
            continue;
        }
        out.push(words[i]);
        i += 1;
    }
    // an immediately repeated phrase of 2-6 words: keep the later copy (it carries the punctuation)
    let mut n = 6;
    while n >= 2 {
        let mut j = 0;
        while j + 2 * n <= out.len() {
            let a: Vec<String> = out[j..j + n].iter().map(|w| core(w)).collect();
            let b: Vec<String> = out[j + n..j + 2 * n].iter().map(|w| core(w)).collect();
            if a == b && !a.iter().all(|w| *w == a[0]) && a.iter().all(|w| !w.is_empty()) {
                out.drain(j..j + n);
            } else {
                j += 1;
            }
        }
        n -= 1;
    }
    out.into_iter().map(String::from).collect()
}

/// Splits a list marker ("- ", "1. ") from the line.
fn split_marker(line: &str) -> (&str, &str) {
    for m in ["- ", "* "] {
        if let Some(rest) = line.strip_prefix(m) {
            return (m, rest);
        }
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if digits > 0 && line[digits..].starts_with(". ") {
        return (&line[..digits + 2], &line[digits + 2..]);
    }
    ("", line)
}

/// Capital letters at sentence starts and after list markers: the model writes "casual" text in lowercase.
pub fn capitalise(text: &str) -> String {
    text.split('\n')
        .map(|line| {
            let (marker, body) = split_marker(line);
            let mut start = true;
            let words: Vec<String> = body
                .split_whitespace()
                .map(|w| {
                    let mut t = w.to_string();
                    if start {
                        if let Some(i) = t.find(char::is_alphabetic) {
                            let c = t[i..].chars().next().unwrap_or('a');
                            t.replace_range(i..i + c.len_utf8(), &c.to_uppercase().collect::<String>());
                        }
                    }
                    let l = w.to_lowercase();
                    start = w.ends_with(['.', '?', '!']) && !l.ends_with("a.m.") && !l.ends_with("p.m.") && !l.ends_with("e.g.") && !l.ends_with("i.e.");
                    t
                })
                .collect();
            format!("{marker}{}", words.join(" "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

const OPENERS: &[&str] = &["okay", "ok", "yeah", "yes", "hello", "hi", "hey", "anyway", "however", "actually", "basically", "honestly", "alright"];
const AUX: &[&str] = &["can", "could", "would", "will", "do", "does", "did", "is", "are", "was", "were", "should", "am", "isn't", "aren't", "don't", "doesn't", "didn't", "can't", "won't", "wouldn't", "shouldn't", "couldn't", "wasn't", "weren't", "has", "have", "had"];
const WH: &[&str] = &["what", "when", "where", "who", "whom", "whose", "why", "how", "which"];
const PRONOUNS: &[&str] = &["i", "we", "you", "they", "he", "she", "it", "that", "this", "the", "there", "my", "your", "our"];

fn is_question(seg: &[String]) -> bool {
    let lead = seg.iter().take_while(|w| { let c = core(w); OPENERS.contains(&c.as_str()) || matches!(c.as_str(), "so" | "and" | "but" | "well" | "then" | "please" | "also" | "now") }).count();
    let c: Vec<String> = seg.iter().skip(lead).take(4).map(|w| core(w)).collect();
    let Some(first) = c.first() else { return false };
    let aux = |i: usize| c.get(i).is_some_and(|w| AUX.contains(&w.as_str()));
    if AUX.contains(&first.as_str()) {
        let w1 = c.get(1).map(String::as_str).unwrap_or("");
        // "do not forget", "do something", "have a great day": commands, not questions
        return w1 != "not" && (PRONOUNS.contains(&w1) || !matches!(first.as_str(), "do" | "have"));
    }
    if WH.contains(&first.as_str()) {
        return aux(1) || (aux(2) && c.get(1).is_some_and(|w| !PRONOUNS.contains(&w.as_str()) && !matches!(w.as_str(), "said" | "got" | "was" | "is")));
    }
    false
}

/// Unpunctuated speech runs sentences together ("...by friday please confirm", "...a client call can we do it"):
/// a period goes before a request or question opener that clearly starts a new sentence. Narrow on purpose.
fn run_on_breaks(words: &mut [String]) {
    // before these a new sentence cannot start: the word before joins or governs the next clause
    const AFTER_NO: &[&str] = &[
        "and", "but", "so", "or", "if", "that", "whether", "how", "what", "why", "when", "where", "who", "because", "then", "me", "him", "her", "us", "them", "i", "we", "they", "you", "to", "not", "just", "also", "as", "kindly", "will", "can", "could", "would",
        "thank", "say", "please", "think", "know", "hope", "believe", "said", "feel", "guess", "see", "wish", "sure", "glad", "sorry", "tell", "told", "mean", "means", "like", "than", "while", "before", "after", "until", "since", "though", "although", "unless",
        "once", "is", "are", "was", "were", "am", "be", "been", "it", "he", "she", "do", "did", "does", "make", "makes", "let", "all", "both", "which", "because", "afraid", "first", "second", "third", "finally", "lastly", "next", "today", "tomorrow", "yesterday", "tonight", "now", "later", "soon", "again", "always", "never", "still", "even", "only", "maybe", "certain", "hoping", "thought", "maybe", "perhaps", "probably", "of", "for", "in", "on",
    ];
    let ends = |w: &String| {
        let l = w.to_lowercase();
        w.ends_with(['.', '?', '!']) && !l.ends_with("a.m.") && !l.ends_with("p.m.")
    };
    for i in 3..words.len() {
        if words[i - 1].ends_with(['.', '?', '!', ',', ';', ':']) {
            continue;
        }
        let start = words[..i].iter().rposition(ends).map_or(0, |p| p + 1);
        let sentence_len = i - start;
        // "If I had known earlier I would...": the opening clause of a subordinate sentence is not a sentence
        if sentence_len < 3 || matches!(core(&words[start]).as_str(), "if" | "when" | "after" | "before" | "although" | "while" | "since" | "because" | "as" | "unless" | "once" | "whenever" | "though") {
            continue;
        }
        let c = |k: usize| words.get(k).map(|w| core(w)).unwrap_or_default();
        let prev = c(i - 1);
        let opens = !AFTER_NO.contains(&prev.as_str())
            && match c(i).as_str() {
                "please" | "kindly" => true,
                "let" => c(i + 1) == "me" && c(i + 2) == "know",
                "can" | "could" | "would" | "will" => matches!(c(i + 1).as_str(), "you" | "we"),
                "do" | "are" => c(i + 1) == "you",
                "sorry" => c(i + 1) == "for",
                // a new clause with its own subject, once the sentence is already a full one
                "i" => sentence_len >= 5 && matches!(c(i + 1).as_str(), "will" | "have" | "really" | "am" | "would" | "went" | "look" | "hope" | "wanted" | "need" | "think" | "can" | "also" | "just" | "apologize" | "appreciate"),
                "we" => sentence_len >= 5 && matches!(c(i + 1).as_str(), "should" | "are" | "will" | "have" | "can" | "apologize" | "would" | "need" | "look" | "also" | "appreciate"),
                "it" => sentence_len >= 5 && matches!(c(i + 1).as_str(), "will" | "would" | "should"),
                _ => false,
            };
        if opens {
            let mark = if is_question(&words[start..i]) { '?' } else { '.' };
            words[i - 1].push(mark);
        }
    }
}

/// Punctuation and capitals for text that has little or none (whisper/CTC output, or the rule-based
/// fallback): sentence capitals, a comma after an opener ("okay, ..."), before "but" and "so we",
/// and a final period or question mark. Existing punctuation is never removed or doubled.
pub fn punctuate(text: &str, commas: bool) -> String {
    let multiline = text.contains('\n');
    text.split('\n')
        .map(|line| {
            let (marker, body) = split_marker(line);
            let mut words: Vec<String> = body.split_whitespace().map(String::from).collect();
            if words.is_empty() {
                return line.to_string();
            }
            let n = words.len();
            if commas {
                if n >= 4 && OPENERS.contains(&core(&words[0]).as_str()) && !words[1..3].iter().any(|w| w.ends_with(['.', '?', '!'])) && !words[0].ends_with([',', '.', '?', '!', ':', ';']) {
                    words[0].push(',');
                }
                for i in 3..n {
                    let w = core(&words[i]);
                    let clause_start = !words[i - 1].ends_with([',', '.', '?', '!', ':', ';']);
                    if clause_start && w == "but" && i + 1 < n {
                        words[i - 1].push(',');
                    }
                }
                run_on_breaks(&mut words);
            }
            // sentence capitals and "i'm"/"i'll"
            let mut start = true;
            for w in words.iter_mut() {
                if w.as_str() == "i" || w.starts_with("i,") || w.starts_with("i'") {
                    w.replace_range(0..1, "I");
                }
                const DAYS: &[&str] = &["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "january", "february", "april", "june", "july", "august", "september", "october", "november", "december"];
                if DAYS.contains(&core(w).as_str()) && !start {
                    if let Some(i) = w.find(char::is_alphabetic) {
                        w.replace_range(i..i + 1, &w[i..i + 1].to_uppercase());
                    }
                }
                if start {
                    if let Some(i) = w.find(char::is_alphabetic) {
                        let c = w[i..].chars().next().unwrap_or('a');
                        w.replace_range(i..i + c.len_utf8(), &c.to_uppercase().collect::<String>());
                    }
                }
                let l = w.to_lowercase();
                start = w.ends_with(['.', '?', '!']) && !l.ends_with("a.m.") && !l.ends_with("p.m.") && !l.ends_with("e.g.") && !l.ends_with("i.e.") && !l.ends_with("etc.");
            }
            // final mark, decided by the last sentence only
            let last = words.last().cloned().unwrap_or_default();
            // list items, greetings and sign-offs ("Hi John,", "Best regards,") are not sentences
            let sentence = marker.is_empty() && !last.ends_with(',') && (!multiline || n >= 4);
            if sentence && !last.ends_with(['.', '?', '!', ':', ';', ')', '"', '…']) && last.chars().any(char::is_alphanumeric) {
                let seg_start = words.iter().rposition(|w| w.ends_with(['.', '?', '!']) && !w.to_lowercase().ends_with("p.m.") && !w.to_lowercase().ends_with("a.m.")).map_or(0, |i| i + 1);
                let seg = &words[seg_start.min(n - 1)..];
                let tag = seg.len() > 2 && core(seg.last().expect("non-empty")) == "right" && seg[seg.len() - 2].ends_with(',');
                let mark = if is_question(seg) || tag { "?" } else { "." };
                let l = words.len() - 1;
                words[l].push_str(mark);
            }
            format!("{marker}{}", words.join(" "))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Written-language forms for the formal registers: "gonna" -> "going to", and (formal only) no contractions.
pub fn formalise(text: &str, expand_contractions: bool) -> String {
    const INFORMAL: &[(&str, &str)] = &[("gonna", "going to"), ("wanna", "want to"), ("gotta", "have to"), ("kinda", "kind of"), ("sorta", "sort of"), ("lemme", "let me"), ("gimme", "give me"), ("dunno", "do not know")];
    const CONTRACTED: &[(&str, &str)] = &[("don't", "do not"), ("doesn't", "does not"), ("didn't", "did not"), ("can't", "cannot"), ("won't", "will not"), ("isn't", "is not"), ("aren't", "are not"), ("wasn't", "was not"), ("weren't", "were not"), ("haven't", "have not"), ("hasn't", "has not"), ("hadn't", "had not"), ("shouldn't", "should not"), ("couldn't", "could not"), ("wouldn't", "would not"), ("i'm", "I am"), ("i've", "I have"), ("i'll", "I will"), ("you're", "you are"), ("they're", "they are"), ("we're", "we are"), ("we've", "we have"), ("you've", "you have"), ("they've", "they have"), ("you'll", "you will"), ("we'll", "we will"), ("they'll", "they will")];
    text.split('\n')
        .map(|line| {
            line.split(' ')
                .map(|tok| {
                    let c = core(tok);
                    let table = INFORMAL.iter().chain(if expand_contractions { CONTRACTED.iter() } else { [].iter() });
                    match table.clone().find(|(from, _)| *from == c) {
                        Some((_, to)) => swap(tok, to),
                        None => tok.to_string(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixes_agreement_tense_and_contractions() {
        assert_eq!(polish("Tomorrow we meets at 10 in the room."), "Tomorrow we meet at 10 in the room.");
        assert_eq!(polish("Please let me know if you has any question."), "Please let me know if you have any questions.");
        assert_eq!(polish("Yesterday, I go to the doctor and he tell me to rest."), "Yesterday, I went to the doctor and he told me to rest.");
        assert_eq!(polish("My battery drains fast and it overheat sometimes."), "My battery drains fast and it overheats sometimes.");
        assert_eq!(polish("He don't know. i dont care"), "He doesn't know. I don't care");
        assert_eq!(polish("Their is a problem."), "There is a problem.");
        assert_eq!(polish("If I would have known earlier, I will have told you."), "If I had known earlier, I would have told you.");
        assert_eq!(polish("The customers is upset and we discuss about it."), "The customers are upset and we discuss it.");
        assert_eq!(polish("The status is green, the news was good."), "The status is green, the news was good.");
        assert_eq!(polish("I seen the email."), "I saw the email.");
        assert_eq!(polish("The meeting is at 3:30pm or 10am."), "The meeting is at 3:30 p.m. or 10 a.m.");
        assert_eq!(polish("Meet at 5pm."), "Meet at 5 p.m.");
        assert_eq!(polish("Their going to the store, and me and him was late."), "They're going to the store, and he and I were late.");
        assert_eq!(polish("Their meeting is at noon."), "Their meeting is at noon.");
        assert_eq!(polish("It is from like a like a college, yeah, and I like, really it."), "It is from like a college, and I like, really it.");
        assert_eq!(polish("I was going to send it I was going to send it on Monday."), "I was going to send it on Monday.");
        assert_eq!(polish("We did it, you know, and then, I mean, left."), "We did it, and then, left.");
    }

    #[test]
    fn leaves_correct_text_alone() {
        for s in ["Did he have the file?", "Let it go.", "She said we need it, and it works.", "I think we should go.", "If I were you, I would go.", "Make it work.", "They have the keys.", "I will tell him tomorrow."] {
            assert_eq!(polish(s), s);
        }
    }

    #[test]
    fn capitalises_sentences_and_list_items() {
        assert_eq!(capitalise("hello there. i am here"), "Hello there. I am here");
        assert_eq!(capitalise("the list:\n- milk\n1. eggs"), "The list:\n- Milk\n1. Eggs");
    }

    #[test]
    fn punctuates_unpunctuated_speech() {
        assert_eq!(punctuate("can you send me the report", true), "Can you send me the report?");
        assert_eq!(punctuate("what time is the meeting tomorrow", true), "What time is the meeting tomorrow?");
        assert_eq!(punctuate("what i need is a quiet room", true), "What I need is a quiet room.");
        assert_eq!(punctuate("do not forget the keys", true), "Do not forget the keys.");
        assert_eq!(punctuate("okay so we ship it on friday", true), "Okay, so we ship it on Friday.");
        assert_eq!(punctuate("it was late so we left but the bus was gone", true), "It was late so we left, but the bus was gone.");
        assert_eq!(punctuate("hello there. how are you", true), "Hello there. How are you?");
        assert_eq!(punctuate("Already done.", true), "Already done.");
        assert_eq!(punctuate("Hi John,\nthanks for the update on the plan\nBest regards,\nSam", true), "Hi John,\nThanks for the update on the plan.\nBest regards,\nSam");
        assert_eq!(punctuate("- milk\n- eggs", true), "- Milk\n- Eggs");
    }

    #[test]
    fn fixes_more_slips() {
        assert_eq!(polish("Me and him goes to the store yesterday and buyed some milk."), "He and I went to the store yesterday and bought some milk.");
        assert_eq!(polish("we should of called. lets go. its not ready"), "we should have called. let's go. it's not ready");
        assert_eq!(formalise("we're gonna go and I don't know", true), "we are going to go and I do not know");
    }
}

// ---- agreement slips a small model leaves behind (each rule is narrow on purpose; measured by eval/fluency.tsv)

/// Singular nouns that take "is/was", never "are/were" ("the build were broken").
const SINGULAR_NOUNS: &[&str] = &["build", "server", "website", "site", "page", "file", "system", "app", "project", "meeting", "report", "test", "code", "error", "issue", "problem", "network", "database", "service", "release", "deployment", "email", "message", "document"];
/// Verbs that need an "s" after it/he/she ("it overheat").
const THIRD_PERSON: &[&str] = &["overheat", "drain", "drop", "crash", "fail", "need", "want", "seem", "break", "stop", "start", "freeze", "lag", "load", "keep", "cost", "happen", "matter", "depend", "work", "run", "look", "show", "take", "make", "feel", "sound"];
/// Words before "it/he/she" that make it the subject of the next verb.
const SUBJECT_LEADS: &[&str] = &["and", "but", "because", "since", "while", "so", "when", "if", "that", "then", "or"];

fn split_punct(token: &str) -> (&str, &str, &str) {
    let start = token.find(|c: char| c.is_alphanumeric()).unwrap_or(token.len());
    let end = token.rfind(|c: char| c.is_alphanumeric()).map_or(start, |i| i + token[i..].chars().next().map_or(0, char::len_utf8));
    (&token[..start], &token[start..end], &token[end..])
}

fn keep_case(like: &str, word: &str) -> String {
    if like.chars().next().is_some_and(char::is_uppercase) {
        let mut c = word.chars();
        c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
    } else {
        word.to_string()
    }
}

fn third_person(verb: &str) -> String {
    if verb.ends_with(['s', 'x', 'z']) || verb.ends_with("ch") || verb.ends_with("sh") {
        format!("{verb}es")
    } else if verb.ends_with('y') && !verb.ends_with(['a', 'e', 'o', 'u']) && verb.len() > 2 && !verb[..verb.len() - 1].ends_with(['a', 'e', 'i', 'o', 'u']) {
        format!("{}ies", &verb[..verb.len() - 1])
    } else {
        format!("{verb}s")
    }
}

/// Fixes the agreement slips above. Whole lines are processed word by word; punctuation stays where it is.
pub fn agree(text: &str) -> String {
    text.split('\n').map(agree_line).collect::<Vec<_>>().join("\n")
}

/// Words a possessive "its" is never followed by: "its kinda urgent" is "it's".
fn its_is_follower(next: &str) -> bool {
    matches!(split_punct(next).1.to_lowercase().as_str(), "kinda" | "not" | "been" | "gonna" | "going" | "just" | "really" | "very" | "too" | "still" | "always" | "never" | "fine" | "okay" | "ok" | "urgent" | "important" | "late" | "ready" | "done" | "true" | "a" | "an" | "so" | "also")
}

fn agree_line(line: &str) -> String {
    let mut words: Vec<String> = line.split(' ').map(str::to_string).collect();
    if words.len() > 1 && split_punct(&words[0]).1.eq_ignore_ascii_case("its") && its_is_follower(&words[1]) {
        let (pre, original, suf) = { let (a, b, c) = split_punct(&words[0]); (a.to_string(), b.to_string(), c.to_string()) };
        words[0] = format!("{pre}{}{suf}", keep_case(&original, "it's"));
    }
    for i in 1..words.len() {
        let (pre, core, suf) = { let (a, b, c) = split_punct(&words[i]); (a.to_string(), b.to_lowercase(), c.to_string()) };
        let prev = { let (_, b, c) = split_punct(&words[i - 1]); (b.to_lowercase(), c.to_string()) };
        let before = if i >= 2 { split_punct(&words[i - 2]).1.to_lowercase() } else { String::new() };
        let replacement = match core.as_str() {
            "are" | "were" if SINGULAR_NOUNS.contains(&prev.0.as_str()) && matches!(before.as_str(), "the" | "a" | "this" | "our" | "my" | "your") => {
                Some(if core == "are" { "is" } else { "was" }.to_string())
            }
            // "its kinda urgent" is "it's": only before words a possessive "its" is never followed by.
            "its" if i + 1 < words.len() && its_is_follower(&words[i + 1]) => {
                Some("it's".to_string())
            }
            "there" if i + 1 < words.len() => {
                let next = split_punct(&words[i + 1]).1.to_lowercase();
                matches!(next.as_str(), "part" | "own" | "team" | "turn" | "idea" | "opinion" | "fault").then(|| "their".to_string())
            }
            "question" | "issue" | "comment" | "concern" if matches!(prev.0.as_str(), "any") && matches!(before.as_str(), "have" | "has" | "had" | "got" | "with") => {
                Some(format!("{core}s"))
            }
            v if THIRD_PERSON.contains(&v) && matches!(prev.0.as_str(), "it" | "he" | "she") && prev.1.is_empty() => {
                let lead_ok = i < 2 || SUBJECT_LEADS.contains(&before.as_str()) || words[i - 2].ends_with([',', '.', '?', '!']);
                lead_ok.then(|| third_person(v))
            }
            _ => None,
        };
        if let Some(new) = replacement {
            let (_, original, _) = split_punct(&words[i]);
            words[i] = format!("{pre}{}{suf}", keep_case(original, &new));
        }
    }
    let joined = words.join(" ");
    // "Because ..." is never a sentence of its own after a real sentence: join it with a comma.
    let mut out = joined;
    for sep in [". Because ", "? Because "] {
        while let Some(pos) = out.find(sep) {
            let before = &out[..pos];
            let sentence_words = before.rsplit(['.', '?', '!']).next().unwrap_or(before).split_whitespace().count();
            if sentence_words < 4 {
                break;
            }
            out = format!("{}, because {}", before, &out[pos + sep.len()..]);
        }
    }
    out
}

#[cfg(test)]
mod agree_tests {
    use super::agree;

    #[test]
    fn fixes_the_narrow_slips_and_leaves_normal_text_alone() {
        assert_eq!(agree("its kinda urgent and its not done"), "it's kinda urgent and it's not done");
        assert_eq!(agree("the app lost its name and its icon"), "the app lost its name and its icon");
        assert_eq!(agree("But the build were broken."), "But the build was broken.");
        assert_eq!(agree("the website are down"), "the website is down");
        assert_eq!(agree("and it overheats sometimes"), "and it overheats sometimes");
        assert_eq!(agree("and it overheat sometimes"), "and it overheats sometimes");
        assert_eq!(agree("It fail when I click."), "It fails when I click.");
        assert_eq!(agree("let it drain first"), "let it drain first", "base verb after 'let' is correct");
        assert_eq!(agree("Do you have any question about it?"), "Do you have any questions about it?");
        assert_eq!(agree("they finished there part"), "they finished their part");
        assert_eq!(agree("there is a problem"), "there is a problem");
        assert_eq!(agree("Could you check it? Because the page is down."), "Could you check it, because the page is down.");
        assert_eq!(agree("Why? Because I said so."), "Why? Because I said so.");
        assert_eq!(agree("the servers are fine"), "the servers are fine");
        assert_eq!(super::polish("Your welcome. That is more then enough, I said to much."), "You're welcome. That is more than enough, I said too much.");
        assert_eq!(super::polish("Then we left. Your report is ready."), "Then we left. Your report is ready.");
    }
}
