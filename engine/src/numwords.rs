//! Spoken numbers as values, so the guardrail can compare what was said with what was written.
//! Cardinals ("twenty three thousand four hundred and fifty"), "nine ninety nine" as 9 and 99,
//! "oh"/"zero" digit runs ("nine one two five five five oh one nine nine"). Ordinals are ignored.

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Unit,
    Teen,
    Tens,
    Hundred,
    Scale,
}

fn token(w: &str) -> Option<(Kind, u128)> {
    const UNITS: [&str; 9] = ["one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    const TEENS: [&str; 10] = ["ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];
    if let Some(i) = UNITS.iter().position(|u| *u == w) {
        return Some((Kind::Unit, i as u128 + 1));
    }
    if let Some(i) = TEENS.iter().position(|u| *u == w) {
        return Some((Kind::Teen, i as u128 + 10));
    }
    if let Some(i) = TENS.iter().position(|u| *u == w) {
        return Some((Kind::Tens, (i as u128 + 2) * 10));
    }
    match w {
        "hundred" => Some((Kind::Hundred, 100)),
        "thousand" => Some((Kind::Scale, 1_000)),
        "million" => Some((Kind::Scale, 1_000_000)),
        "billion" => Some((Kind::Scale, 1_000_000_000)),
        _ => None,
    }
}

fn digit(w: &str) -> Option<char> {
    match w {
        "zero" | "oh" => Some('0'),
        _ => token(w).filter(|(k, _)| *k == Kind::Unit).map(|(_, v)| char::from(b'0' + v as u8)),
    }
}

/// Every number in `text` as a plain digit string: "twenty three" -> "23", "nine ninety nine" -> "9", "99".
/// A run of 3+ single digit words also yields the joined digits ("one two three" -> "123").
pub fn spoken_values(text: &str) -> Vec<String> {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|w| w.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase())
        .collect();
    let mut out = Vec::new();
    // Digit runs. "oh" only counts next to digit words, never alone ("oh I see").
    let mut i = 0;
    while i < words.len() {
        let mut j = i;
        let mut run = String::new();
        while let Some(d) = words.get(j).and_then(|w| digit(w)) {
            run.push(d);
            j += 1;
        }
        if run.len() >= 3 && words[i..j].iter().any(|w| w != "oh" && w != "zero") {
            out.push(run);
        }
        i = j.max(i + 1);
    }
    // Cardinals, split where the grammar of a number ends.
    let mut i = 0;
    while i < words.len() {
        let Some((first_kind, first_value)) = token(&words[i]) else {
            if words[i] == "zero" {
                out.push("0".into());
            }
            i += 1;
            continue;
        };
        let (mut total, mut cur, mut last, mut last_scale) = (0u128, 0u128, first_kind, u128::MAX);
        let mut j = i;
        let (mut kind, mut value) = (first_kind, first_value);
        loop {
            let ok = j == i
                || match (last, kind) {
                    (Kind::Hundred | Kind::Scale, Kind::Unit | Kind::Teen | Kind::Tens) => true,
                    (Kind::Tens, Kind::Unit) => true,
                    (Kind::Unit | Kind::Teen | Kind::Tens, Kind::Hundred) => cur < 100,
                    (Kind::Unit | Kind::Teen | Kind::Tens | Kind::Hundred, Kind::Scale) => value < last_scale,
                    _ => false,
                };
            if !ok {
                break;
            }
            match kind {
                Kind::Unit | Kind::Teen | Kind::Tens => cur += value,
                Kind::Hundred => cur = cur.max(1) * 100,
                Kind::Scale => {
                    total += cur.max(1) * value;
                    cur = 0;
                    last_scale = value;
                }
            }
            last = kind;
            j += 1;
            // "and" joins "hundred"/"thousand" to what follows ("four hundred and fifty")
            let mut k = j;
            if words.get(k).is_some_and(|w| w == "and") && matches!(last, Kind::Hundred | Kind::Scale) {
                k += 1;
            }
            match words.get(k).and_then(|w| token(w)) {
                Some((nk, nv)) => {
                    if k > j && !matches!(nk, Kind::Unit | Kind::Teen | Kind::Tens) {
                        break;
                    }
                    j = k;
                    (kind, value) = (nk, nv);
                }
                None => break,
            }
        }
        out.push((total + cur).to_string());
        i = j;
    }
    out
}


// ---- inverse text normalisation for the rules path: "twenty three thousand dollars" -> "$23,000"

/// Splits "twenty-five" into two words when both are number words.
fn split_hyphens(w: &str) -> Vec<String> {
    let low = w.to_lowercase();
    let (pre, rest) = low.split_at(low.find(|c: char| c.is_alphanumeric()).unwrap_or(0));
    let core_end = rest.rfind(|c: char| c.is_alphanumeric()).map_or(0, |i| i + 1);
    let (core, post) = rest.split_at(core_end);
    let parts: Vec<&str> = core.split('-').collect();
    if parts.len() == 2 && token(parts[0]).is_some() && (token(parts[1]).is_some() || ordinal_unit(parts[1]).is_some()) {
        return vec![format!("{pre}{}", parts[0]), format!("{}{post}", parts[1])];
    }
    vec![w.to_string()]
}

fn ordinal_unit(w: &str) -> Option<u32> {
    Some(match w {
        "first" => 1, "second" => 2, "third" => 3, "fourth" => 4, "fifth" => 5, "sixth" => 6, "seventh" => 7, "eighth" => 8, "ninth" => 9, "tenth" => 10,
        "eleventh" => 11, "twelfth" => 12, "thirteenth" => 13, "fourteenth" => 14, "fifteenth" => 15, "sixteenth" => 16, "seventeenth" => 17, "eighteenth" => 18,
        "nineteenth" => 19, "twentieth" => 20, "thirtieth" => 30, _ => return None,
    })
}

const MONTHS: &[&str] = &["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// One token split into leading punctuation, lower-case word, trailing punctuation.
struct Tok {
    pre: String,
    word: String,
    post: String,
}

fn tok(raw: &str) -> Tok {
    let start = raw.find(|c: char| c.is_alphanumeric()).unwrap_or(raw.len());
    let end = raw.rfind(|c: char| c.is_alphanumeric()).map_or(start, |i| i + raw[i..].chars().next().map_or(0, char::len_utf8));
    Tok { pre: raw[..start].to_string(), word: raw[start..end].to_lowercase(), post: raw[end..].to_string() }
}

/// A cardinal at `i` ("twenty three thousand four hundred and fifty"): (value, next index). It must start
/// with a unit, teen or tens word and never spans a word that carries punctuation.
fn cardinal(w: &[Tok], i: usize) -> Option<(u128, usize)> {
    let (first_kind, first_value) = token(&w.get(i)?.word)?;
    if matches!(first_kind, Kind::Hundred | Kind::Scale) {
        return None;
    }
    let (mut total, mut cur, mut last, mut last_scale) = (0u128, 0u128, first_kind, u128::MAX);
    let mut j = i;
    let (mut kind, mut value) = (first_kind, first_value);
    loop {
        let ok = j == i
            || match (last, kind) {
                (Kind::Hundred | Kind::Scale, Kind::Unit | Kind::Teen | Kind::Tens) => true,
                (Kind::Tens, Kind::Unit) => true,
                (Kind::Unit | Kind::Teen | Kind::Tens, Kind::Hundred) => cur < 100,
                (Kind::Unit | Kind::Teen | Kind::Tens | Kind::Hundred, Kind::Scale) => value < last_scale,
                _ => false,
            };
        if !ok {
            break;
        }
        match kind {
            Kind::Unit | Kind::Teen | Kind::Tens => cur += value,
            Kind::Hundred => cur = cur.max(1) * 100,
            Kind::Scale => {
                total += cur.max(1) * value;
                cur = 0;
                last_scale = value;
            }
        }
        last = kind;
        j += 1;
        if !w[j - 1].post.is_empty() {
            break;
        }
        let mut k = j;
        if w.get(k).is_some_and(|t| t.word == "and") && matches!(last, Kind::Hundred | Kind::Scale) && w[k].post.is_empty() && w[k].pre.is_empty() {
            k += 1;
        }
        match w.get(k).filter(|t| t.pre.is_empty()).and_then(|t| token(&t.word)) {
            Some((nk, nv)) => {
                if k > j && !matches!(nk, Kind::Unit | Kind::Teen | Kind::Tens) {
                    break;
                }
                j = k;
                (kind, value) = (nk, nv);
            }
            None => break,
        }
    }
    Some((total + cur, j))
}

/// "first" .. "thirty first": (value, next index).
fn ordinal(w: &[Tok], i: usize) -> Option<(u32, usize)> {
    let word = &w.get(i)?.word;
    if let Some(n) = ordinal_unit(word) {
        return Some((n, i + 1));
    }
    let tens = match word.as_str() { "twenty" => 20, "thirty" => 30, _ => return None };
    let unit = ordinal_unit(&w.get(i + 1)?.word).filter(|u| (1..=9).contains(u))?;
    w[i].post.is_empty().then_some((tens + unit, i + 2))
}

fn suffix(n: u32) -> &'static str {
    match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    }
}

fn grouped(n: u128) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A run of digit words after "point": "four" -> "4", "four one" -> "41". Returns (digits, next index).
fn digits_after(w: &[Tok], mut i: usize) -> Option<(String, usize)> {
    let mut d = String::new();
    while let Some(c) = w.get(i).and_then(|t| digit(&t.word)).filter(|_| w[i].pre.is_empty()) {
        d.push(c);
        i += 1;
        if !w[i - 1].post.is_empty() {
            break;
        }
    }
    (!d.is_empty()).then_some((d, i))
}

const TLDS: &[&str] = &["com", "org", "net", "io", "dev", "in", "co", "edu", "gov", "app", "ai", "uk", "us", "info", "me", "tv"];
const NOT_LOCAL: &[&str] = &["me", "you", "it", "us", "them", "him", "her", "home", "work", "noon", "night", "least", "once", "all", "this", "that", "here", "there", "school", "the", "a", "an", "my", "your", "our", "their", "his", "its", "and", "or", "but", "to", "for", "of", "in", "on", "by", "is", "was", "be", "are", "were", "am", "been", "will", "can", "have", "has", "do", "at", "as"];

fn is_label(w: &str) -> bool {
    !w.is_empty() && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// "john dot smith at example dot com" / "example dot com slash help": (text, next index).
fn address(w: &[Tok], i: usize) -> Option<(String, usize)> {
    let plain = |j: usize| w.get(j).is_some_and(|t| t.pre.is_empty() && is_label(&t.word));
    if !plain(i) {
        return None;
    }
    let dotted = |mut j: usize| -> (Vec<String>, usize) {
        // word (dot word)*, no punctuation inside the run
        let mut parts = vec![w[j].word.clone()];
        while w[j].post.is_empty() && w.get(j + 1).is_some_and(|t| t.word == "dot" && t.pre.is_empty() && t.post.is_empty()) && plain(j + 2) {
            parts.push(w[j + 2].word.clone());
            j += 2;
        }
        (parts, j + 1)
    };
    let (local, j) = dotted(i);
    let at = w.get(j).is_some_and(|t| t.word == "at" && t.pre.is_empty() && t.post.is_empty()) && w[j - 1].post.is_empty();
    if at && !(local.len() == 1 && NOT_LOCAL.contains(&local[0].as_str())) && plain(j + 1) {
        let (dom, k) = dotted(j + 1);
        if dom.len() >= 2 && TLDS.contains(&dom.last().expect("non-empty").as_str()) && !w.get(k).is_some_and(|t| t.word == "slash") {
            return Some((format!("{}@{}", local.join("."), dom.join(".")), k));
        }
    }
    // a bare web address: needs a known ending ("amazon dot com"), then optional "slash word" parts
    if local.len() >= 2 && TLDS.contains(&local.last().expect("non-empty").as_str()) || (local.len() == 1 && w.get(i + 1).is_some_and(|t| t.word == "dot") && plain(i + 2) && TLDS.contains(&w[i + 2].word.as_str())) {
        let (parts, mut k) = if local.len() >= 2 { (local, j) } else { (vec![w[i].word.clone(), w[i + 2].word.clone()], i + 3) };
        let mut text = parts.join(".");
        while w[k - 1].post.is_empty() && w.get(k).is_some_and(|t| t.word == "slash" && t.pre.is_empty()) && plain(k + 1) {
            text.push('/');
            text.push_str(&w[k + 1].word);
            k += 2;
        }
        return Some((text, k));
    }
    None
}

/// The time zone-free clock reading at `i`: "ten thirty a m", "three p m", "nine thirty" (after "at"). (text, next index)
fn clock(w: &[Tok], i: usize) -> Option<(String, usize)> {
    let hour = match token(&w[i].word) {
        Some((Kind::Unit | Kind::Teen, v)) if (1..=12).contains(&v) => v,
        _ => return None,
    };
    if !w[i].post.is_empty() && !w[i].post.starts_with('.') && w[i].post != "," {
        return None;
    }
    let after = |j: usize, a: &str| w.get(j).is_some_and(|t| t.word == a);
    // minutes: "thirty", "forty five", "oh five"
    let mut j = i + 1;
    let mut minutes = None;
    if w[i].post.is_empty() {
        if after(j, "oh") && w.get(j + 1).and_then(|t| digit(&t.word)).is_some() {
            minutes = Some(format!("0{}", digit(&w[j + 1].word).expect("checked")));
            j += 2;
        } else if let Some((m, e)) = cardinal(w, j).filter(|(m, _)| (10..=59).contains(m)) {
            minutes = Some(m.to_string());
            j = e;
        }
    }
    let meridiem = |j: usize| -> Option<(&'static str, usize)> {
        let t = w.get(j)?;
        let flat = t.word.replace('.', "");
        let (m, used) = match flat.as_str() {
            "am" => ("a.m.", 1),
            "pm" => ("p.m.", 1),
            "a" | "p" if w.get(j + 1).is_some_and(|n| n.word.replace('.', "") == "m") && t.post.is_empty() => (if flat == "a" { "a.m." } else { "p.m." }, 2),
            _ => return None,
        };
        Some((m, used))
    };
    if let Some((m, used)) = meridiem(j) {
        let end = j + used;
        let tail = w[end - 1].post.trim_start_matches('.');
        let text = match &minutes { Some(mm) => format!("{hour}:{mm} {m}{tail}"), None => format!("{hour} {m}{tail}") };
        return Some((text, end));
    }
    if after(j, "o") && after(j + 1, "clock") && minutes.is_none() {
        return Some((format!("{}{} o'clock{}", w[i].pre, w[i].word, w[j + 1].post), j + 2));
    }
    // "at nine thirty": minutes with a clock-ish word before
    let prev_ok = i > 0 && matches!(w[i - 1].word.as_str(), "at" | "by" | "from" | "to" | "until" | "till" | "around" | "before" | "after" | "since") && w[i - 1].post.is_empty();
    match minutes {
        Some(mm) if prev_ok => Some((format!("{hour}:{mm}{}", w[j - 1].post), j)),
        _ => None,
    }
}

/// Spoken numbers, dates, times, money, percentages, addresses and web links as written text. Numbers up to ten
/// stay as words unless they are a time, money, percent or digit run; ordinals become digits next to a month.
/// Meant for the rules path and as a pre-pass; anything it does not recognise is returned untouched.
pub fn itn(text: &str) -> String {
    let raw: Vec<String> = text.split_whitespace().flat_map(split_hyphens).collect();
    let w: Vec<Tok> = raw.iter().map(|r| tok(r)).collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    let cap = |s: &str| s[..1].to_uppercase() + &s[1..];
    let prev_word = |out_len: usize, i: usize| if out_len > 0 && i > 0 { w[i - 1].word.as_str() } else { "" };
    while i < w.len() {
        let t = &w[i];
        if t.word.is_empty() {
            out.push(raw[i].clone());
            i += 1;
            continue;
        }
        // addresses and links
        if let Some((text, j)) = address(&w, i) {
            out.push(format!("{}{}{}", t.pre, text, w[j - 1].post));
            i = j;
            continue;
        }
        // clock times
        if let Some((text, j)) = clock(&w, i) {
            out.push(format!("{}{}", t.pre, text.trim_start_matches(&t.pre)));
            i = j;
            continue;
        }
        // dates: "march third", "the twenty first of december", "december twelve"
        let month_before = i > 0 && MONTHS.contains(&w[i - 1].word.as_str()) && w[i - 1].post.is_empty();
        if let Some((n, j)) = ordinal(&w, i) {
            let of_month = w.get(j).is_some_and(|x| x.word == "of") && w.get(j + 1).is_some_and(|x| MONTHS.contains(&x.word.as_str()));
            // "the fifteenth to the nineteenth of december": the first date of a range
            let range = w.get(j).is_some_and(|x| matches!(x.word.as_str(), "to" | "through" | "till" | "until")) && {
                let k = j + 1 + usize::from(w.get(j + 1).is_some_and(|x| x.word == "the"));
                ordinal(&w, k).is_some_and(|(_, e)| w.get(e).is_some_and(|x| x.word == "of") && w.get(e + 1).is_some_and(|x| MONTHS.contains(&x.word.as_str())))
            };
            let month_after = w.get(j).is_some_and(|x| MONTHS.contains(&x.word.as_str()));
            if month_before || of_month || range || month_after || n >= 20 {
                if month_before && out.last().is_some_and(|l| MONTHS.contains(&l.to_lowercase().trim_matches(|c: char| !c.is_alphabetic()))) {
                    let l = out.pop().expect("checked");
                    out.push(cap(&l));
                }
                let num = if month_before { n.to_string() } else { format!("{n}{}", suffix(n)) };
                if month_after {
                    // "twelfth december" -> "12th December"
                    out.push(format!("{}{num}", t.pre));
                    out.push(format!("{}{}", cap(&w[j].word), w[j].post));
                    i = j + 1;
                    continue;
                }
                out.push(format!("{}{}{}", t.pre, num, w[j - 1].post));
                if of_month {
                    // "of" stays; the month gets its capital
                    out.push(w[j].word.clone());
                    out.push(format!("{}{}", cap(&w[j + 1].word), w[j + 1].post));
                    i = j + 2;
                } else {
                    i = j;
                }
                continue;
            }
        }
        if MONTHS.contains(&t.word.as_str()) && t.post.is_empty() && t.word != "may" {
            if let Some((n, _)) = cardinal(&w, i + 1).filter(|(n, e)| (1..=31).contains(n) && *e == i + 2 && !matches!(w.get(*e).map(|x| x.word.as_str()), Some("percent" | "dollars" | "people" | "items" | "minutes" | "hours" | "days"))) {
                let tail = &w[i + 1];
                out.push(format!("{}{} {}{}", t.pre, cap(&t.word), n, tail.post));
                i += 2;
                continue;
            }
        }
        // years: "twenty twenty six", "nineteen ninety nine"
        if matches!(t.word.as_str(), "nineteen" | "twenty") && t.post.is_empty() && (MONTHS.contains(&prev_word(out.len(), i)) || matches!(prev_word(out.len(), i), "in" | "of" | "since" | "by" | "until" | "from" | "before" | "after" | "year")) {
            let second = if w.get(i + 1).is_some_and(|x| x.word == "oh") { w.get(i + 2).and_then(|x| digit(&x.word)).map(|d| (d.to_digit(10).expect("digit") as u128, i + 3)) } else { cardinal(&w, i + 1) };
            if let Some((v, j)) = second.filter(|(v, _)| *v < 100 && (*v >= 10 || w.get(i + 1).is_some_and(|x| x.word == "oh"))) {
                let year = (if t.word == "nineteen" { 1900 } else { 2000 }) + v;
                out.push(format!("{}{year}{}", t.pre, w[j - 1].post));
                i = j;
                continue;
            }
        }
        // numbers
        if let Some((value, mut j)) = cardinal(&w, i) {
            let mut text = String::new();
            let mut decimal = false;
            // "twelve point five", "two point four point one"
            if w.get(j).is_some_and(|x| x.word == "point") && w[j - 1].post.is_empty() && w[j].post.is_empty() {
                if let Some((d, e)) = digits_after(&w, j + 1) {
                    text = format!("{value}.{d}");
                    j = e;
                    decimal = true;
                    while w.get(j).is_some_and(|x| x.word == "point") && w[j - 1].post.is_empty() {
                        match digits_after(&w, j + 1) {
                            Some((d, e)) => {
                                text.push('.');
                                text.push_str(&d);
                                j = e;
                            }
                            None => break,
                        }
                    }
                }
            }
            // "two point five million": a decimal with a scale word stays "2.5 million"
            let scale = if decimal { w.get(j).filter(|x| w[j - 1].post.is_empty() && matches!(x.word.as_str(), "million" | "billion" | "thousand")).map(|x| x.word.clone()) } else { None };
            if scale.is_some() {
                j += 1;
            }
            let next = w.get(j).map(|x| x.word.as_str()).unwrap_or("");
            let glued = w[j - 1].post.is_empty();
            let mut post = w[j - 1].post.clone();
            let body = if decimal { text.clone() } else if (1900..=2100).contains(&value) && matches!(prev_word(out.len(), i), "in" | "of" | "since" | "by" | "year" | "until") { value.to_string() } else { grouped(value) };
            let body = match &scale { Some(s) => format!("{body} {s}"), None => body };
            let mut used_to = j;
            let mut result: Option<String> = None;
            if glued && matches!(next, "percent" | "per") && (next == "percent" || w.get(j + 1).is_some_and(|x| x.word == "cent")) {
                result = Some(format!("{body}%"));
                used_to = if next == "percent" { j + 1 } else { j + 2 };
            } else if glued && matches!(next, "dollars" | "dollar" | "bucks" | "usd") {
                used_to = j + 1;
                let mut money = format!("${body}");
                // "ninety nine dollars and fifty cents"
                if !decimal && w[j].post.is_empty() && w.get(j + 1).is_some_and(|x| x.word == "and") {
                    if let Some((c, e)) = cardinal(&w, j + 2).filter(|(c, e)| *c < 100 && w.get(*e).is_some_and(|x| x.word == "cents" || x.word == "cent")) {
                        money = format!("${body}.{c:02}");
                        used_to = e + 1;
                    }
                }
                result = Some(money);
            } else if glued && matches!(next, "euros" | "euro") {
                result = Some(format!("€{body}"));
                used_to = j + 1;
            }
            if let Some(r) = result {
                post = w[used_to - 1].post.clone();
                out.push(format!("{}{r}{post}", t.pre));
                i = used_to;
                continue;
            }
            if decimal || value >= 20 {
                // a decimal reading of an ordinary number: leave small whole numbers as words
                out.push(format!("{}{body}{post}", t.pre));
                i = j;
                continue;
            }
        }
        // phone numbers, codes: three or more digit words in a row
        if digit(&t.word).is_some() {
            let mut d = String::new();
            let mut j = i;
            while let Some(c) = w.get(j).and_then(|x| digit(&x.word)) {
                d.push(c);
                j += 1;
                if !w[j - 1].post.is_empty() {
                    break;
                }
            }
            if d.len() >= 3 && w[i..j].iter().any(|x| x.word != "oh" && x.word != "zero") && w[i..j].iter().all(|x| x.pre.is_empty()) {
                out.push(format!("{}{d}{}", t.pre, w[j - 1].post));
                i = j;
                continue;
            }
        }
        out.push(raw[i].clone());
        i += 1;
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::{itn, spoken_values};

    fn v(s: &str) -> Vec<String> {
        spoken_values(s)
    }

    #[test]
    fn cardinals() {
        assert_eq!(v("twenty three thousand four hundred and fifty dollars"), ["23450"]);
        assert_eq!(v("one hundred and one"), ["101"]);
        assert_eq!(v("two thousand and five"), ["2005"]);
        assert_eq!(v("the answer is forty two"), ["42"]);
        assert_eq!(v("three hundred and fifty users"), ["350"]);
    }

    #[test]
    fn price_style_and_years_split_into_parts() {
        assert_eq!(v("nine ninety nine"), ["9", "99"]);
        assert_eq!(v("twenty twenty six"), ["20", "26"]);
        assert_eq!(v("three thirty p m"), ["3", "30"]);
        assert_eq!(v("forty two no sorry forty three"), ["42", "43"]);
    }

    #[test]
    fn digit_runs_and_oh() {
        assert!(v("nine one two five five five oh one nine nine").contains(&"9125550199".to_string()));
        assert!(v("room four oh two").contains(&"402".to_string()));
        assert_eq!(v("oh I see"), Vec::<String>::new());
        assert_eq!(v("the first and second of may"), Vec::<String>::new());
    }

    #[test]
    fn inverse_text_normalisation() {
        for (said, want) in [
            ("the total came to twenty three thousand four hundred and fifty dollars", "the total came to $23,450"),
            ("it costs ninety nine dollars and fifty cents", "it costs $99.50"),
            ("we grew revenue by twelve point five percent last quarter", "we grew revenue by 12.5% last quarter"),
            ("a ten percent discount", "a 10% discount"),
            ("version two point four point one fixes the crash", "version 2.4.1 fixes the crash"),
            ("the budget is two point five million dollars", "the budget is $2.5 million"),
            ("the meeting is at three thirty p m tomorrow", "the meeting is at 3:30 p.m. tomorrow"),
            ("review at ten thirty a m in the main room", "review at 10:30 a.m. in the main room"),
            ("call me at five p m or after six", "call me at 5 p.m. or after six"),
            ("can we move the standup to ten fifteen instead of ten", "can we move the standup to 10:15 instead of ten"),
            ("see you at five o clock", "see you at five o'clock"),
            ("the event is on the twenty first of december", "the event is on the 21st of December"),
            ("the flight leaves on march third", "the flight leaves on March 3"),
            ("the flight is on the fifteenth of january", "the flight is on the 15th of January"),
            ("it takes around forty five minutes", "it takes around 45 minutes"),
            ("we need five people for the first phase and ten for the second", "we need five people for the first phase and ten for the second"),
            ("the order was for one thousand two hundred and five items", "the order was for 1,205 items"),
            ("the invoice number is eight four seven two one", "the invoice number is 84721"),
            ("room four oh two", "room 402"), ("the fifteenth to the nineteenth of december", "the 15th to the 19th of December"), ("on twelfth december", "on 12th December"),
            ("in twenty twenty six we launch", "in 2026 we launch"),
            ("send it to john dot smith at example dot com", "send it to john.smith@example.com"),
            ("please email it to support at whispr dot dev before noon", "please email it to support@whispr.dev before noon"),
            ("the docs are at example dot com slash help please", "the docs are at example.com/help please"),
            ("meet me at the office", "meet me at the office"),
            ("fifty thousand rupees", "50,000 rupees"),
            ("thirty-five items", "35 items"),
            ("one of the two", "one of the two"),
        ] {
            assert_eq!(itn(said), want, "{said}");
        }
    }
}

#[cfg(test)]
mod value_parity {
    // The same cases as core/src/test/kotlin/com/whispr/core/dictation/NumWordsTest.kt (the Kotlin port).
    #[test]
    fn cardinals_digit_runs_and_prices_are_values() {
        assert_eq!(super::spoken_values("twenty three thousand four hundred and fifty people"), ["23450"]);
        assert_eq!(super::spoken_values("it costs nine ninety nine"), ["9", "99"]);
        assert_eq!(super::spoken_values("call nine one two five five five oh one nine nine"), ["9125550199", "9", "1", "2", "5", "5", "5", "1", "9", "9"]);
        assert!(super::spoken_values("oh I see").is_empty());
    }
}
