//! The user's free-text "custom instructions" ("Use British spelling. Sign emails as Sam. Product
//! names: Voicio, Parakeet."). General clean-up models get them in their prompt; S1-mini cannot
//! read free text, so the patterns below are applied as deterministic rules after any clean-up.
//! Each rule only swaps spelling, a name, punctuation marks or a sign-off line: never numbers or meaning.

use std::collections::HashMap;
use std::sync::OnceLock;

pub const MAX_CHARS: usize = 500;

/// Control characters out (newlines and tabs become spaces' worth of layout), length capped.
pub fn sanitize(text: &str) -> String {
    let kept: String = text.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).map(|c| if c == '\t' { ' ' } else { c }).collect();
    kept.trim().chars().take(MAX_CHARS).collect()
}

#[derive(Debug, Default, PartialEq)]
pub struct Rules {
    /// Some(true): British, Some(false): American.
    pub british: Option<bool>,
    pub no_exclamation: bool,
    pub no_emoji: bool,
    pub sign_off: Option<String>,
    pub terms: Vec<String>,
}

impl Rules {
    pub fn is_empty(&self) -> bool {
        *self == Rules::default()
    }
}

/// Reads the patterns this module can apply out of free text; everything else is ignored.
pub fn parse(instructions: &str) -> Rules {
    let mut r = Rules::default();
    for clause in clauses(&sanitize(instructions)) {
        let lower = clause.to_ascii_lowercase();
        let negated = ["no ", "never", "avoid", "don't", "dont", "do not", "without", "stop", "remove"].iter().any(|n| lower.contains(n));
        if let Some(i) = lower.find(':').filter(|&i| is_term_label(&lower[..i])) {
            r.terms.extend(clause[i + 1..].split([',', ';']).map(|t| t.trim().trim_matches(['"', '\'', '.']).trim()).filter(|t| usable_term(t)).map(String::from));
            continue;
        }
        if ["british", "uk english", "uk spelling", "en-gb", "en_gb"].iter().any(|k| lower.contains(k)) {
            r.british = Some(true);
        } else if ["american", "us english", "us spelling", "en-us", "en_us"].iter().any(|k| lower.contains(k)) {
            r.british = Some(false);
        }
        if lower.contains("exclamation") && negated {
            r.no_exclamation = true;
        }
        if (lower.contains("emoji") && negated) || lower.contains("plain text") {
            r.no_emoji = true;
        }
        for key in ["sign off as ", "sign-off as ", "sign off with ", "sign emails as ", "sign emails with ", "sign email as ", "sign it as ", "sign them as ", "sign as ", "sign with ", "sign off: ", "sign-off: ", "signature: "] {
            if let Some(i) = lower.find(key) {
                let name = clause[i + key.len()..].trim().trim_matches(['"', '\'']).trim();
                let name = name.split(" if ").next().unwrap_or(name).trim();
                if (1..=40).contains(&name.chars().count()) && name.chars().any(char::is_alphabetic) && name.split_whitespace().count() <= 4 {
                    r.sign_off = Some(name.to_string());
                }
                break;
            }
        }
    }
    r
}

/// Sentences and lines; a '.' inside "Node.js" or "3.5" does not end one.
fn clauses(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let end = c == '\n' || (matches!(c, '.' | '!' | '?') && chars.get(i + 1).is_none_or(|n| n.is_whitespace()));
        if end {
            out.push(String::new());
        } else {
            out.last_mut().unwrap().push(c);
        }
    }
    out.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn is_term_label(label: &str) -> bool {
    let l = label.trim();
    ["names", "name", "terms", "term", "words", "spellings", "spell", "vocabulary", "brands", "products", "people"].iter().any(|k| l.ends_with(k))
}

fn usable_term(t: &str) -> bool {
    t.chars().count() <= 40 && t.chars().any(char::is_alphabetic) && t.chars().all(|c| c.is_alphanumeric() || " .'&+#-_".contains(c))
}

// British stem, American stem, shared suffixes.
const OUR: &[&str] = &["", "s", "ed", "ing", "ful", "able", "ite", "ites", "al"];
const ISE: &[&str] = &["e", "es", "ed", "ing", "ation", "ations", "er", "ers"];
const ONE: &[&str] = &["", "s"];
const LL: &[&str] = &["ed", "ing", "er", "ers"];
const PAIRS: &[(&str, &str, &[&str])] = &[
    ("colour", "color", OUR), ("favour", "favor", OUR), ("honour", "honor", OUR), ("behaviour", "behavior", OUR), ("neighbour", "neighbor", OUR),
    ("humour", "humor", OUR), ("flavour", "flavor", OUR), ("harbour", "harbor", OUR), ("rumour", "rumor", OUR), ("armour", "armor", OUR), ("odour", "odor", OUR),
    ("organis", "organiz", ISE), ("recognis", "recogniz", ISE), ("realis", "realiz", ISE), ("apologis", "apologiz", ISE), ("summaris", "summariz", ISE),
    ("prioritis", "prioritiz", ISE), ("finalis", "finaliz", ISE), ("customis", "customiz", ISE), ("minimis", "minimiz", ISE), ("maximis", "maximiz", ISE),
    ("optimis", "optimiz", ISE), ("authoris", "authoriz", ISE), ("categoris", "categoriz", ISE), ("emphasis", "emphasiz", &["e", "es", "ed", "ing"]), ("criticis", "criticiz", ISE),
    ("specialis", "specializ", ISE), ("utilis", "utiliz", ISE), ("standardis", "standardiz", ISE), ("normalis", "normaliz", ISE), ("memoris", "memoriz", ISE),
    ("visualis", "visualiz", ISE), ("synchronis", "synchroniz", ISE), ("centralis", "centraliz", ISE), ("localis", "localiz", ISE), ("analys", "analyz", &["e", "es", "ed", "ing", "er", "ers"]),
    ("centre", "center", ONE), ("litre", "liter", ONE), ("theatre", "theater", ONE), ("fibre", "fiber", ONE), ("kilometre", "kilometer", ONE), ("centimetre", "centimeter", ONE), ("millimetre", "millimeter", ONE),
    ("defence", "defense", ONE), ("offence", "offense", ONE), ("pretence", "pretense", ONE), ("catalogue", "catalog", ONE),
    ("travell", "travel", LL), ("cancell", "cancel", LL), ("labell", "label", LL), ("modell", "model", LL), ("levell", "level", LL), ("signall", "signal", LL), ("fuell", "fuel", LL),
    ("grey", "gray", ONE), ("ageing", "aging", &[""]), ("judgement", "judgment", ONE), ("acknowledgement", "acknowledgment", ONE), ("fulfil", "fulfill", &[""]), ("enrol", "enroll", &[""]),
    ("instalment", "installment", ONE), ("skilful", "skillful", &[""]), ("wilful", "willful", &[""]), ("cosy", "cozy", &[""]), ("sceptic", "skeptic", &["", "s", "al"]),
    ("jewellery", "jewelry", &[""]), ("pyjamas", "pajamas", &[""]), ("plough", "plow", ONE), ("mould", "mold", ONE), ("moustache", "mustache", ONE), ("sulphur", "sulfur", &[""]),
    ("artefact", "artifact", ONE), ("manoeuvre", "maneuver", ONE), ("paediatric", "pediatric", &[""]), ("anaemia", "anemia", &[""]), ("encyclopaedia", "encyclopedia", &[""]),
    ("aluminium", "aluminum", &[""]), ("tyres", "tires", &[""]),
];
/// American forms with a second British meaning or use: never converted to British.
const ONE_WAY: &[&str] = &["tyres", "tires", "mould", "mold", "plough", "plow"];

fn maps() -> &'static (HashMap<String, String>, HashMap<String, String>) {
    static M: OnceLock<(HashMap<String, String>, HashMap<String, String>)> = OnceLock::new();
    M.get_or_init(|| {
        let (mut to_us, mut to_uk) = (HashMap::new(), HashMap::new());
        for (b, a, suffixes) in PAIRS {
            for s in *suffixes {
                let (bw, aw) = (format!("{b}{s}"), format!("{a}{s}"));
                if !ONE_WAY.contains(&aw.as_str()) {
                    to_uk.insert(aw.clone(), bw.clone());
                }
                to_us.insert(bw, aw);
            }
        }
        // "meters", "license", "program", "practice": American and British senses differ, so only the clear -tre/-ce nouns above are used.
        (to_us, to_uk)
    })
}

fn with_case(word: &str, new: &str) -> String {
    if word.len() > 1 && word.chars().all(char::is_uppercase) {
        new.to_uppercase()
    } else if word.chars().next().is_some_and(char::is_uppercase) {
        new[..1].to_uppercase() + &new[1..]
    } else {
        new.to_string()
    }
}

fn spelling(text: &str, british: bool) -> String {
    let (to_us, to_uk) = maps();
    let map = if british { to_uk } else { to_us };
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_alphabetic() {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let mut j = i;
        while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
            j += 1;
        }
        let word: String = chars[i..j].iter().collect();
        let (prev, next, after) = (i.checked_sub(1).map(|k| chars[k]), chars.get(j).copied(), chars.get(j + 1).copied());
        let embedded = prev.is_some_and(|p| matches!(p, '@' | '/' | '_' | '.' | '#' | '\\' | '-')) || matches!(next, Some('@' | '/' | '_')) || (next == Some('.') && after.is_some_and(char::is_alphanumeric));
        match map.get(&word.to_lowercase()) {
            Some(new) if !embedded => out.push_str(&with_case(&word, new)),
            _ => out.push_str(&word),
        }
        i = j;
    }
    out
}

/// Whole-word, case-insensitive: "voicio" -> "Voicio". ASCII case folding keeps byte offsets valid.
fn fix_terms(text: &str, terms: &[String]) -> String {
    let mut out = text.to_string();
    for term in terms {
        let (lo, tl) = (out.to_ascii_lowercase(), term.to_ascii_lowercase());
        let (mut res, mut from) = (String::new(), 0);
        while let Some(p) = lo[from..].find(&tl) {
            let (s, e) = (from + p, from + p + tl.len());
            let word = |c: char| c.is_alphanumeric() || c == '_';
            let ok = !out[..s].chars().next_back().is_some_and(word) && !out[e..].chars().next().is_some_and(word) && !out[..s].ends_with(['@', '/', '.']) && !out[e..].starts_with(['@', '/']);
            res.push_str(&out[from..s]);
            res.push_str(if ok { term } else { &out[s..e] });
            from = e;
        }
        res.push_str(&out[from..]);
        out = res;
    }
    out
}

fn no_exclamation(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '!' || chars.peek() == Some(&'=') {
            out.push(c);
            continue;
        }
        while chars.peek() == Some(&'!') {
            chars.next();
        }
        if !out.ends_with(['.', '?', '!']) && !matches!(chars.peek(), Some('?')) {
            out.push('.');
        }
    }
    out
}

fn is_emoji(c: char) -> bool {
    matches!(c as u32, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B50 | 0x2B55 | 0xFE0F | 0x200D | 0x1F1E6..=0x1F1FF)
}

fn no_emoji(text: &str) -> String {
    if !text.chars().any(is_emoji) {
        return text.to_string();
    }
    let stripped: String = text.chars().filter(|&c| !is_emoji(c)).collect();
    let tidy = stripped.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n");
    [" .", " ,", " !", " ?"].iter().fold(tidy, |t, p| t.replace(p, &p[1..]))
}

/// Email only: a greeting first and a closing ("Best regards,") near the end; the name after it is replaced.
fn sign_off(text: &str, name: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let first = lines.first().map(|l| l.trim().to_ascii_lowercase()).unwrap_or_default();
    if lines.len() < 3 || !["dear ", "hi ", "hi,", "hello", "hey "].iter().any(|g| first.starts_with(g)) {
        return text.to_string();
    }
    const CLOSINGS: &[&str] = &["best regards", "kind regards", "warm regards", "regards", "best wishes", "sincerely", "yours sincerely", "yours faithfully", "yours truly", "cheers", "thanks", "thank you", "best", "many thanks", "all the best", "take care"];
    let is_closing = |l: &str| {
        let t = l.trim().trim_end_matches([',', '.', '!']).to_ascii_lowercase();
        CLOSINGS.contains(&t.as_str())
    };
    let n = lines.len();
    let closing_at = if is_closing(lines[n - 1]) { Some(n - 1) } else if n >= 2 && is_closing(lines[n - 2]) { Some(n - 2) } else { None };
    let Some(c) = closing_at.filter(|&c| c >= 2) else { return text.to_string() };
    let tail = lines.get(c + 1).map(|l| l.trim()).unwrap_or("");
    if tail.split_whitespace().count() > 4 || tail.ends_with(['.', '?']) && tail.split_whitespace().count() > 2 {
        return text.to_string(); // a sentence, not a name
    }
    let mut kept: Vec<String> = lines[..=c].iter().map(|l| l.to_string()).collect();
    if !kept[c].trim_end().ends_with(',') {
        let t = kept[c].trim_end().trim_end_matches(['.', '!']).to_string();
        kept[c] = format!("{t},");
    }
    kept.push(name.to_string());
    kept.join("\n")
}

/// Applies the parsed rules to cleaned text. Empty instructions: the text unchanged.
pub fn apply(text: &str, instructions: &str) -> String {
    if instructions.trim().is_empty() || text.is_empty() {
        return text.to_string();
    }
    let r = parse(instructions);
    let mut t = text.to_string();
    if let Some(b) = r.british {
        t = spelling(&t, b);
    }
    if r.no_exclamation {
        t = no_exclamation(&t);
    }
    if r.no_emoji {
        t = no_emoji(&t);
    }
    if let Some(name) = &r.sign_off {
        t = sign_off(&t, name);
    }
    if !r.terms.is_empty() {
        t = fix_terms(&t, &r.terms);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn british_and_american_spelling() {
        assert_eq!(apply("I organized the color theme. Colors are great.", "Use British spelling."), "I organised the colour theme. Colours are great.");
        assert_eq!(apply("We recognise the behaviour of the centre.", "Please use American English"), "We recognize the behavior of the center.");
        assert_eq!(apply("He travelled and cancelled it.", "use British spelling"), "He travelled and cancelled it.");
        assert_eq!(apply("He traveled and canceled it.", "use British spelling"), "He travelled and cancelled it.");
        // senses that differ are left alone
        assert_eq!(apply("Install the program and the tires.", "British spelling"), "Install the program and the tires.");
        // emails and URLs are not respelled
        assert_eq!(apply("Mail color@example.com or see example.com/color.", "British spelling"), "Mail color@example.com or see example.com/color.");
    }

    #[test]
    fn exclamation_and_emoji() {
        assert_eq!(apply("Great news! See you soon!!", "Never use exclamation marks."), "Great news. See you soon.");
        assert_eq!(apply("a != b", "No exclamation marks"), "a != b");
        assert_eq!(apply("Nice work \u{1F600} thanks \u{1F44D}", "no emojis"), "Nice work thanks");
        assert_eq!(apply("Fine \u{2764}\u{FE0F}.", "Plain text only."), "Fine.");
    }

    #[test]
    fn names_and_terms() {
        assert_eq!(apply("i use voicio with parakeet daily", "Product names: Voicio, Parakeet."), "i use Voicio with Parakeet daily");
        assert_eq!(apply("Mail voicio@x.com about voicios", "Names: Voicio"), "Mail voicio@x.com about voicios");
        assert_eq!(apply("ask open ai", "Terms: OpenAI, Open AI"), "ask Open AI");
        // numbers can never be a term
        assert_eq!(apply("it costs 5", "Terms: 5, 55"), "it costs 5");
    }

    #[test]
    fn sign_off_only_in_emails() {
        let mail = "Hi John,\nThanks for the update.\nBest regards,\nSarah";
        assert_eq!(apply(mail, "Sign emails as Manas."), "Hi John,\nThanks for the update.\nBest regards,\nManas");
        assert_eq!(apply("Hi John,\nThanks for the update.\nBest regards,", "sign off as Manas"), "Hi John,\nThanks for the update.\nBest regards,\nManas");
        let plain = "Thanks for the update.\nBest regards,\nSarah";
        assert_eq!(apply(plain, "Sign emails as Manas."), plain);
    }

    #[test]
    fn ignored_and_sanitised() {
        assert_eq!(apply("Keep it short and sweet.", "Keep it short. Be concise."), "Keep it short and sweet.");
        assert_eq!(apply("Hello.", ""), "Hello.");
        assert_eq!(sanitize("a\u{0}b\u{7}c").as_str(), "abc");
        assert_eq!(sanitize(&"x".repeat(900)).chars().count(), MAX_CHARS);
        let r = parse("Use British spelling. Never use exclamation marks. Sign emails as Manas. Product names: Voicio, Parakeet.");
        assert_eq!((r.british, r.no_exclamation, r.sign_off.as_deref(), r.terms.len()), (Some(true), true, Some("Manas"), 2));
    }
}
