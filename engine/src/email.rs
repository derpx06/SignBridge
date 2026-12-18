//! Dictated emails: the greeting ("hi dana", "dear mr rao"), the closing ("thanks and regards") with the
//! sender's name, and the body between them. They are found by rule on the spoken words, so the layout never
//! depends on the cleanup model: only the body goes to the model (or the rules), and the parts are put back
//! as "Hi Dana,", a blank line, the paragraphs, a blank line, "Thanks," and the name on its own line.

/// The three parts of a dictated email; any of them can be missing.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Parts {
    /// "Hi Dana," (finished, with its comma).
    pub greeting: Option<String>,
    /// The words between greeting and closing, as spoken.
    pub body: String,
    /// "Best regards," and the name ("Amit"), if one was said.
    pub closing: Option<(String, Option<String>)>,
}

fn key(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'').to_lowercase()
}

fn cap(w: &str) -> String {
    let mut c = w.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}

const SALUTATIONS: &[&str] = &["dear", "hi", "hello", "hey", "hiya", "respected", "greetings"];
const TITLES: &[(&str, &str)] = &[("mr", "Mr."), ("mrs", "Mrs."), ("ms", "Ms."), ("dr", "Dr."), ("prof", "Prof."), ("professor", "Professor"), ("miss", "Miss"), ("mister", "Mr.")];
/// Addressees that are not a person's name ("hi team"): lower case after the casual greetings.
const GROUPS: &[&str] = &["team", "all", "everyone", "everybody", "guys", "folks", "there", "friends", "colleagues", "customer", "sir", "madam", "maam", "manager", "recipient", "teammates", "both", "support"];
/// Words that start a sentence, so the greeting has no name in it ("hi i have not received my order").
const STARTERS: &[&str] = &[
    "i", "i'm", "i've", "i'll", "i'd", "we", "we're", "we've", "we'll", "the", "this", "that", "these", "those", "my", "our", "your", "it", "it's", "its", "there", "here", "just", "please", "thanks", "thank", "can", "could", "would", "will", "should", "hope",
    "hoping", "quick", "are", "is", "am", "was", "were", "do", "does", "did", "have", "has", "had", "how", "what", "when", "where", "why", "who", "sorry", "as", "so", "and", "but", "for", "per", "following", "kindly", "regarding", "further", "good", "today",
    "tomorrow", "yesterday", "attached", "wanted", "want", "need", "needed", "let", "looks", "looking", "trust", "reaching", "writing", "apologies", "unfortunately", "also", "if", "with", "any", "um", "uh", "hey", "hello", "hi", "a", "an", "to", "in", "on", "at",
    "no", "yes", "okay", "ok", "see", "not", "first", "next", "new", "last", "one", "some", "many", "much", "very", "really", "still", "now", "then", "again", "thanks,", "once", "yeah",
];
const STOP: &[&str] = &[
    "the", "a", "an", "and", "or", "is", "are", "to", "for", "of", "in", "on", "at", "it", "you", "me", "my", "i", "we", "he", "she", "they", "so", "but", "if", "as", "be", "by", "this", "that", "with", "from", "not", "no", "yes", "will", "can", "have", "has", "was",
    "were", "do", "did", "am", "please", "kindly", "just", "very", "all", "your", "our", "us", "them", "him", "her", "his", "their", "its", "which", "who", "what", "when", "where", "how", "why", "than", "then", "too", "also", "again", "soon", "later", "today",
    "tomorrow", "yesterday", "tonight", "now", "here", "there", "up", "out", "off", "over", "about", "any", "some", "more", "much", "many", "one", "two", "three",
];

/// Closing phrases (lower case, the words as spoken) and how they are written. Strong ones are accepted even without a greeting.
const CLOSINGS: &[(&str, &str, bool)] = &[
    ("thanks and regards", "Thanks and regards", true),
    ("thank you and regards", "Thank you and regards", true),
    ("with best regards", "With best regards", true),
    ("with kind regards", "With kind regards", true),
    ("with warm regards", "With warm regards", true),
    ("with regards", "With regards", true),
    ("best regards", "Best regards", true),
    ("kind regards", "Kind regards", true),
    ("warm regards", "Warm regards", true),
    ("regards", "Regards", true),
    ("best wishes", "Best wishes", true),
    ("warm wishes", "Warm wishes", true),
    ("sincerely yours", "Sincerely yours", true),
    ("yours sincerely", "Yours sincerely", true),
    ("yours faithfully", "Yours faithfully", true),
    ("yours truly", "Yours truly", true),
    ("yours respectfully", "Yours respectfully", true),
    ("respectfully", "Respectfully", true),
    ("sincerely", "Sincerely", true),
    ("cheers", "Cheers", true),
    ("cordially", "Cordially", true),
    ("thanking you", "Thanking you", false),
    ("many thanks", "Many thanks", false),
    ("thanks again", "Thanks again", false),
    ("thank you very much", "Thank you very much", false),
    ("thank you", "Thank you", false),
    ("thanks", "Thanks", false),
    ("all the best", "All the best", false),
    ("take care", "Take care", false),
    ("talk soon", "Talk soon", false),
    ("best", "Best", false),
    ("love", "Love", false),
];

fn plain_name(w: &str) -> bool {
    let k = key(w);
    !k.is_empty() && k.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '-') && !STOP.contains(&k.as_str()) && !CLOSINGS.iter().any(|c| c.0 == k)
}

fn name_case(w: &str) -> String {
    let w = w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'');
    let w = if w.len() <= 2 { w } else { w.trim_end_matches('.') };
    if w.chars().any(char::is_uppercase) { w.to_string() } else { cap(w) }
}

/// "hi dana" / "dear mr. rao" / "respected sir": (greeting line, words used).
fn greeting(words: &[&str]) -> Option<(String, usize)> {
    let sal = key(words.first()?);
    if !SALUTATIONS.contains(&sal.as_str()) || words.len() < 2 {
        return None;
    }
    let formal = sal == "dear" || sal == "respected";
    let k1 = key(words[1]);
    let mut name: Vec<String> = Vec::new();
    let mut used = 1;
    if let Some((_, written)) = TITLES.iter().find(|t| t.0 == k1) {
        // "dear mr rao": the title and the name after it
        name.push(written.to_string());
        used = 2;
        if !words[1].ends_with(',') {
            if let Some(n) = words.get(2).filter(|n| plain_name(n)) {
                name.push(name_case(n));
                used = 3;
            }
        }
    } else if GROUPS.contains(&k1.as_str()) {
        let title_like = matches!(k1.as_str(), "sir" | "madam" | "maam" | "customer" | "manager" | "recipient");
        name.push(if k1 == "maam" { "Madam".into() } else if formal || title_like { cap(&k1) } else { k1.clone() });
        used = 2;
        if k1 == "sir" && words.get(2).is_some_and(|x| key(x) == "or") && words.get(3).is_some_and(|x| matches!(key(x).as_str(), "madam" | "maam")) {
            name.extend(["or".to_string(), "Madam".to_string()]);
            used = 4;
        }
    } else if plain_name(words[1]) && (!STARTERS.contains(&k1.as_str()) || words[1].ends_with(',')) {
        name.push(name_case(words[1]));
        used = 2;
        // "Hi Priya Sharma, ..." from a punctuating recogniser: a second name word before the comma
        if !words[1].ends_with([',', '!']) && words.get(2).is_some_and(|w| w.ends_with(',') && plain_name(w)) {
            name.push(name_case(words[2]));
            used = 3;
        }
    }
    let sal_written = cap(&sal);
    let line = if name.is_empty() { format!("{sal_written},") } else { format!("{sal_written} {},", name.join(" ")) };
    Some((line, used))
}

/// A determiner before a weak closing makes it an ordinary word ("the best thing", "my love").
const DETERMINERS: &[&str] = &["the", "a", "an", "my", "your", "our", "his", "her", "their", "this", "that", "very", "of", "for", "with", "in", "on", "at", "by"];

/// The closing at the end of `words`: (phrase as written, name words, index where the closing starts).
fn closing(words: &[&str], has_greeting: bool) -> Option<(String, Option<String>, usize)> {
    for names in 0..=3usize {
        if words.len() <= names {
            break;
        }
        let end = words.len() - names; // exclusive: the closing phrase ends here
        let name_words = &words[end..];
        if !name_words.iter().all(|w| plain_name(w)) {
            continue;
        }
        for (phrase, written, strong) in CLOSINGS {
            let n = phrase.split(' ').count();
            if end < n || !(*strong || has_greeting) {
                continue;
            }
            if words[end - n..end].iter().map(|w| key(w)).collect::<Vec<_>>().join(" ") != *phrase {
                continue;
            }
            if !*strong && end > n && DETERMINERS.contains(&key(words[end - n - 1]).as_str()) {
                continue;
            }
            let name = (!name_words.is_empty()).then(|| name_words.iter().map(|w| name_case(w)).collect::<Vec<_>>().join(" "));
            return Some((written.to_string(), name, end - n));
        }
    }
    None
}

/// Finds greeting, body and closing in what was said. None when there is neither a greeting nor a closing.
pub fn split(raw: &str) -> Option<Parts> {
    let words: Vec<&str> = raw.split_whitespace().collect();
    let mut start = 0;
    let mut parts = Parts::default();
    if let Some((g, used)) = greeting(&words) {
        parts.greeting = Some(g);
        start = used;
    }
    let rest = &words[start..];
    let mut end = rest.len();
    if let Some((phrase, name, at)) = closing(rest, parts.greeting.is_some()) {
        // a closing cannot be the whole message when there is no greeting
        if parts.greeting.is_some() || at >= 3 {
            parts.closing = Some((phrase, name));
            end = at;
        }
    }
    if parts.greeting.is_none() && parts.closing.is_none() {
        return None;
    }
    let body: Vec<&str> = rest[..end].to_vec();
    parts.body = body.join(" ").trim_end_matches([',', ';', ':']).to_string();
    Some(parts)
}

/// True when the dictation is an email with at least a greeting and a closing, plus a few words between.
pub fn looks_like_email(raw: &str) -> bool {
    split(raw).is_some_and(|p| p.greeting.is_some() && p.closing.is_some() && p.body.split_whitespace().count() >= 3)
}

/// Puts the cleaned body back between greeting and closing.
pub fn assemble(parts: &Parts, body: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(g) = &parts.greeting {
        out.push(g.clone());
    }
    let body = body.trim();
    if !body.is_empty() {
        out.push(body.to_string());
    }
    if let Some((phrase, name)) = &parts.closing {
        out.push(match name {
            Some(n) => format!("{phrase},\n{n}"),
            None => format!("{phrase},"),
        });
    }
    out.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(s: &str) -> Option<String> {
        split(s).and_then(|p| p.greeting)
    }

    #[test]
    fn greetings_and_names() {
        assert_eq!(g("hi dana the draft looks good").as_deref(), Some("Hi Dana,"));
        assert_eq!(g("hi team the review is on").as_deref(), Some("Hi team,"));
        assert_eq!(g("dear sir i am writing").as_deref(), Some("Dear Sir,"));
        assert_eq!(g("dear sir or madam i am writing").as_deref(), Some("Dear Sir or Madam,"));
        assert_eq!(g("dear mr mehta i would like").as_deref(), Some("Dear Mr. Mehta,"));
        assert_eq!(g("Dear Mr. Singh, I am writing to confirm").as_deref(), Some("Dear Mr. Singh,"));
        assert_eq!(g("hi i have not received my order").as_deref(), Some("Hi,"));
        assert_eq!(g("hello sir this is to inform you").as_deref(), Some("Hello Sir,"));
        assert_eq!(g("dear customer we are sorry").as_deref(), Some("Dear Customer,"));
        assert_eq!(g("Hi John, how are you"), Some("Hi John,".into()));
        assert_eq!(g("the draft looks good"), None);
    }

    #[test]
    fn closings_and_names() {
        let p = split("hi dana the draft looks good thanks manas").unwrap();
        assert_eq!((p.body.as_str(), p.closing), ("the draft looks good", Some(("Thanks".into(), Some("Manas".into())))));
        let p = split("hello team the review is on best regards neha").unwrap();
        assert_eq!(p.closing, Some(("Best regards".into(), Some("Neha".into()))));
        let p = split("hi ravi send it thanks and regards suresh kumar").unwrap();
        assert_eq!(p.closing, Some(("Thanks and regards".into(), Some("Suresh Kumar".into()))));
        let p = split("dear ms kapoor thank you for the reply i updated it thank you rahul").unwrap();
        assert_eq!((p.body.as_str(), p.closing), ("thank you for the reply i updated it", Some(("Thank you".into(), Some("Rahul".into())))));
        let p = split("hi all the deployment went fine thanks").unwrap();
        assert_eq!(p.closing, Some(("Thanks".into(), None)));
        // not a closing: a name does not follow a plain sentence
        assert_eq!(split("hi dana that was the best thing ever").unwrap().closing, None);
    }

    #[test]
    fn assembles_the_layout() {
        let p = split("hi dana the draft looks good thanks manas").unwrap();
        assert_eq!(assemble(&p, "The draft looks good."), "Hi Dana,\n\nThe draft looks good.\n\nThanks,\nManas");
    }
}
