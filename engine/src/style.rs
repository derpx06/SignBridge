//! How the cleanup model should write: the three control axes S1-mini was trained on, plus short
//! spoken directives ("email mode", "make it formal") that change them for one dictation.
//!
//! S1-mini does one job and does not follow free-form instructions, so "instructions" are mapped
//! onto its trained axes here. Anything outside those sets would make the model produce garbage.

/// Register: how much of the speaker's voice survives.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Styling {
    Casual,
    SemiCasual,
    #[default]
    SemiFormal,
    Formal,
}

/// Whether enumerations may become bullet lists.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Structure {
    /// Prose, unless the speaker enumerates (first/second/third, "one ... two ... three", "as a list")
    /// or dictates an email (greeting and sign-off): then the whole dictation is laid out as one.
    #[default]
    Auto,
    Prose,
    Lists,
}

/// Destination conventions.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Context {
    #[default]
    General,
    Email,
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct CleanupStyle {
    pub styling: Styling,
    pub structure: Structure,
    pub context: Context,
    /// Spoken instructions ("make it formal", "as a list") are typed as words, not obeyed.
    pub ignore_voice: bool,
    /// The model is skipped for this dictation (low memory) but the rules still run: never type raw text.
    pub rules_only: bool,
    /// The user's custom instructions (sanitised); see `instructions`.
    pub instructions: String,
    /// Lists are written 1. 2. 3. (the speaker said "numbered list" or "steps").
    pub numbered: bool,
}

impl Styling {
    pub fn as_str(self) -> &'static str {
        match self {
            Styling::Casual => "casual",
            Styling::SemiCasual => "semi-casual",
            Styling::SemiFormal => "semi-formal",
            Styling::Formal => "formal",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().replace([' ', '_'], "-").as_str() {
            "casual" => Some(Styling::Casual),
            "semi-casual" => Some(Styling::SemiCasual),
            "semi-formal" => Some(Styling::SemiFormal),
            "formal" => Some(Styling::Formal),
            _ => None,
        }
    }
}

impl Structure {
    pub fn as_str(self) -> &'static str {
        match self {
            // the model was only trained on prose and lists: Auto is prose until `resolve` finds a list or an email
            Structure::Auto | Structure::Prose => "prose",
            Structure::Lists => "lists",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Structure::Auto),
            "prose" => Some(Structure::Prose),
            "lists" | "list" => Some(Structure::Lists),
            _ => None,
        }
    }
}

impl Context {
    pub fn as_str(self) -> &'static str {
        match self {
            Context::General => "general",
            Context::Email => "email",
        }
    }
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "general" => Some(Context::General),
            "email" => Some(Context::Email),
            _ => None,
        }
    }
}

impl CleanupStyle {
    /// The exact control line the model was trained on.
    pub fn control_line(&self) -> String {
        format!("[Styling: {}] [Structure: {}] [Context: {}]", self.styling.as_str(), self.structure.as_str(), self.context.as_str())
    }

    /// `"semi-formal,prose,general"`: how the agent hands the style to the worker.
    pub fn encode(&self) -> String {
        let structure = if self.structure == Structure::Auto { "auto" } else { self.structure.as_str() };
        format!("{},{},{}", self.styling.as_str(), structure, self.context.as_str())
    }

    /// Tolerant inverse of [`encode`](Self::encode): anything unknown keeps its default.
    pub fn decode(text: &str) -> Self {
        let mut parts = text.split(',');
        Self {
            styling: parts.next().and_then(Styling::parse).unwrap_or_default(),
            structure: parts.next().and_then(Structure::parse).unwrap_or_default(),
            context: parts.next().and_then(Context::parse).unwrap_or_default(),
            ignore_voice: false,
            rules_only: false,
            instructions: String::new(),
            numbered: false,
        }
        .with_flags(text)
    }

    pub fn with_instructions(mut self, text: &str) -> Self {
        self.instructions = crate::instructions::sanitize(text);
        self
    }

    fn with_flags(mut self, text: &str) -> Self {
        for flag in text.split(',').skip(3).map(str::trim) {
            self.ignore_voice |= flag == "novoice";
            self.rules_only |= flag == "rules";
        }
        self
    }

    /// Lists and emails are laid out over the whole dictation, so they cannot be cleaned one
    /// utterance at a time while the user is still speaking.
    pub fn needs_whole_text(&self) -> bool {
        self.structure == Structure::Lists || self.context == Context::Email
    }

    /// For `Structure::Auto`: looks at the whole dictation and switches to lists or email layout when
    /// the speaker clearly dictated one. Explicit choices are returned unchanged.
    pub fn resolve(mut self, raw: &str) -> Self {
        if self.structure != Structure::Auto {
            return self;
        }
        let words: Vec<String> = raw.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()).filter(|w| !w.is_empty()).collect();
        if self.context == Context::General && looks_like_email(&if self.is_voice_on() { crate::spoken::punct(raw) } else { raw.to_string() }) {
            self.context = Context::Email;
        }
        if looks_enumerated(&words) {
            self.structure = Structure::Lists;
        }
        self
    }

    /// The whole dictation: takes spoken commands off its start and end, applies them, then resolves "auto".
    /// The bool says a command was found (the text must then be cleaned as a whole, not utterance by utterance).
    pub fn resolve_text(self, raw: &str) -> (Self, String, bool) {
        if !self.is_voice_on() {
            let s = self.resolve(raw);
            return (s, raw.to_string(), false);
        }
        let (d, text) = extract_directive(raw);
        let style = self.apply(&d).resolve(&text);
        (style, text, !d.is_empty())
    }

    pub fn is_voice_on(&self) -> bool {
        !self.ignore_voice
    }

    pub fn apply(mut self, d: &Directive) -> Self {
        self.styling = d.styling.unwrap_or(self.styling);
        self.structure = d.structure.unwrap_or(self.structure);
        self.context = d.context.unwrap_or(self.context);
        self.numbered |= d.numbered;
        self
    }
}

/// "dear maria ... regards john": a greeting first and a closing last (see `email`).
fn looks_like_email(raw: &str) -> bool {
    crate::email::looks_like_email(raw)
}

/// First/second/third, "one ... two ... three" after a colon-like lead, or a bulleted request.
fn looks_enumerated(w: &[String]) -> bool {
    // "the first was too expensive, the second ..." is prose; "first we fix ... second we update" is a list
    let has = |x: &str| w.iter().enumerate().any(|(i, v)| v == x && (i == 0 || !matches!(w[i - 1].as_str(), "the" | "a" | "our" | "my" | "that" | "this")));
    let ordinals = ["first", "second", "third", "fourth"].iter().filter(|o| has(o)).count();
    // "early next week" is a date, not a list step
    let next_step = w.iter().enumerate().any(|(i, v)| v == "next" && !w.get(i + 1).is_some_and(|n| matches!(n.as_str(), "week" | "month" | "year" | "time" | "quarter" | "weekend" | "sprint" | "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday")));
    if has("first") && has("second") && ordinals >= 2 && (has("third") || has("finally") || has("lastly") || next_step) {
        return true;
    }
    let pos = |x: &str| w.iter().position(|v| v == x);
    // "action items one update ... two email ... three book": numbers in order
    if let (Some(a), Some(b), Some(c)) = (pos("one"), pos("two"), pos("three")) {
        if a < b && b < c && b - a >= 2 && c - b >= 2 && w.iter().any(|v| matches!(v.as_str(), "items" | "steps" | "points" | "tasks" | "things" | "list" | "agenda" | "numbers")) {
            return true;
        }
    }
    // "bullet milk bullet eggs bullet bread"
    w.iter().filter(|v| *v == "bullet").count() >= 2 || w.windows(2).any(|p| p[0] == "bullet" && matches!(p[1].as_str(), "point" | "points" | "list"))
}

/// Settings found in what was said ("write it as a list", "make it formal", "email mode").
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Directive {
    pub styling: Option<Styling>,
    pub structure: Option<Structure>,
    pub context: Option<Context>,
    /// "numbered list" / "steps": a list with 1. 2. 3. instead of bullets.
    pub numbered: bool,
}

impl Directive {
    pub fn is_empty(&self) -> bool {
        *self == Directive::default()
    }
}

#[derive(Clone, Copy)]
enum Effect {
    Styling(Styling),
    Structure(Structure),
    Context(Context),
    Numbered,
}

impl Directive {
    fn set(&mut self, e: Effect) {
        match e {
            Effect::Styling(s) => self.styling = Some(s),
            Effect::Structure(s) => self.structure = Some(s),
            Effect::Context(c) => self.context = Some(c),
            Effect::Numbered => {
                self.structure = Some(Structure::Lists);
                self.numbered = true;
            }
        }
    }
}

// ---- the command grammar:  [lead-in] [verb [it|this|...] [as|in|into|to]] [a] TARGET [and [as|in] TARGET]...
// A command only counts at the start of the dictation, or at its very end ("... make it a list").

/// Words that may open a command without being part of it.
const LEADS: &[&[&str]] = &[
    &["please"], &["kindly"], &["okay"], &["ok"], &["so"], &["um"], &["uh"], &["hey"], &["alright"], &["now"], &["and"], &["then"], &["just"], &["can", "you"], &["could", "you"], &["would", "you"], &["will", "you"],
    &["i", "want", "you", "to"], &["i", "need", "you", "to"], &["i", "want", "this", "to", "be"], &["i", "want", "it", "to", "be"], &["i", "want", "this"], &["i", "want", "it"], &["i", "want"], &["i", "would", "like", "this"],
    &["i", "would", "like", "it"], &["i", "would", "like"], &["i'd", "like"], &["i", "need"], &["let's"], &["lets"], &["let", "us"], &["go", "ahead", "and"], &["to"],
];
const VERBS: &[&str] = &["write", "make", "put", "format", "turn", "give", "type", "convert", "present", "do", "keep", "set", "use", "structure", "organize", "organise", "list", "write"];
/// What the verb acts on ("make it", "turn all of this", "give me this").
const OBJECTS: &[&str] = &["it", "this", "that", "these", "them", "everything", "all", "of", "me"];
const PREPS: &[&str] = &["as", "into", "in", "to", "be", "like", "using", "with"];
const ARTICLES: &[&str] = &["a", "an", "the", "some"];
const SUFFIXES: &[&str] = &["mode", "format", "tone", "style", "way", "manner", "version", "form", "formatting"];
/// Said just after a command ("make it a list please").
const POLITE: &[&str] = &["please", "thanks", "thank", "you", "okay", "ok"];

const TARGETS: &[(&[&str], Effect)] = &[
    (&["semi", "formal"], Effect::Styling(Styling::SemiFormal)),
    (&["semi", "casual"], Effect::Styling(Styling::SemiCasual)),
    (&["more", "formal"], Effect::Styling(Styling::Formal)),
    (&["more", "casual"], Effect::Styling(Styling::Casual)),
    (&["formal"], Effect::Styling(Styling::Formal)),
    (&["formally"], Effect::Styling(Styling::Formal)),
    (&["professional"], Effect::Styling(Styling::Formal)),
    (&["professionally"], Effect::Styling(Styling::Formal)),
    (&["casual"], Effect::Styling(Styling::Casual)),
    (&["casually"], Effect::Styling(Styling::Casual)),
    (&["informal"], Effect::Styling(Styling::Casual)),
    (&["email"], Effect::Context(Context::Email)),
    (&["e", "mail"], Effect::Context(Context::Email)),
    (&["numbered", "list"], Effect::Numbered),
    (&["numbered", "steps"], Effect::Numbered),
    (&["numbered", "points"], Effect::Numbered),
    (&["numbered"], Effect::Numbered),
    (&["steps"], Effect::Numbered),
    (&["bulleted", "list"], Effect::Structure(Structure::Lists)),
    (&["bullet", "point", "list"], Effect::Structure(Structure::Lists)),
    (&["bullet", "list"], Effect::Structure(Structure::Lists)),
    (&["bullet", "points"], Effect::Structure(Structure::Lists)),
    (&["bullet", "point"], Effect::Structure(Structure::Lists)),
    (&["bullets"], Effect::Structure(Structure::Lists)),
    (&["bulleted"], Effect::Structure(Structure::Lists)),
    (&["checklist"], Effect::Structure(Structure::Lists)),
    (&["list"], Effect::Structure(Structure::Lists)),
    (&["paragraphs"], Effect::Structure(Structure::Prose)),
    (&["paragraph"], Effect::Structure(Structure::Prose)),
    (&["prose"], Effect::Structure(Structure::Prose)),
];

struct Tok {
    key: String,
    start: usize,
    end: usize,
    /// ends a sentence or clause ("list.", "list,")
    marked: bool,
}

fn tokens(text: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        if c.is_whitespace() {
            if let Some(s) = start.take() {
                let raw = &text[s..i];
                let key = raw.trim_matches(|c: char| !c.is_alphanumeric() && c != '\'').to_lowercase().replace('-', " ");
                out.push(Tok { key, start: s, end: i, marked: raw.ends_with(['.', ',', '?', '!', ';', ':']) });
            }
        } else if start.is_none() {
            start = Some(i);
        }
    }
    // "e-mail" / "semi-formal" are two words for the grammar
    let mut split = Vec::new();
    for t in out {
        if t.key.contains(' ') {
            let parts: Vec<&str> = t.key.split(' ').collect();
            let n = parts.len();
            for (j, p) in parts.iter().enumerate() {
                split.push(Tok { key: p.to_string(), start: t.start, end: t.end, marked: t.marked && j + 1 == n });
            }
        } else {
            split.push(t);
        }
    }
    split
}

fn at(k: &[Tok], i: usize) -> &str {
    k.get(i).map(|t| t.key.as_str()).unwrap_or("")
}

fn matches_at(k: &[Tok], i: usize, phrase: &[&str]) -> bool {
    phrase.iter().enumerate().all(|(j, w)| at(k, i + j) == *w)
}

fn skip_leads(k: &[Tok], mut i: usize) -> usize {
    'again: loop {
        let mut best: Option<usize> = None;
        for l in LEADS {
            if matches_at(k, i, l) && best.is_none_or(|b| l.len() > b) {
                best = Some(l.len());
            }
        }
        match best {
            Some(n) => {
                i += n;
                continue 'again;
            }
            None => return i,
        }
    }
}

/// One target at `i`: (effect, next index, saw a "mode"-style suffix).
fn target(k: &[Tok], i: usize) -> Option<(Effect, usize, bool)> {
    let (phrase, effect) = TARGETS.iter().filter(|(p, _)| matches_at(k, i, p)).max_by_key(|(p, _)| p.len())?;
    let mut j = i + phrase.len();
    let suffix = SUFFIXES.contains(&at(k, j));
    if suffix {
        j += 1;
    }
    Some((*effect, j, suffix))
}

/// "formal and as a list": a target, then more of them joined by and / as / in.
fn target_chain(k: &[Tok], i: usize, d: &mut Directive) -> Option<usize> {
    let (e, mut j, _) = target(k, i)?;
    d.set(e);
    loop {
        let mut p = j;
        while matches!(at(k, p), "and" | "as" | "in" | "into" | "with" | "using" | "a" | "an" | "the") && p < j + 3 {
            p += 1;
        }
        match target(k, p).filter(|_| p > j) {
            Some((e, q, _)) => {
                d.set(e);
                j = q;
            }
            None => return Some(j),
        }
    }
}

/// A command starting at `i` (after any lead-ins): (what it sets, next index). `bare` allows "as a list" with no verb.
fn command(k: &[Tok], i: usize, bare: bool) -> Option<(Directive, usize)> {
    let j = skip_leads(k, i);
    let mut d = Directive::default();
    if VERBS.contains(&at(k, j)) {
        let mut p = j + 1;
        let mut obj = false;
        while OBJECTS.contains(&at(k, p)) {
            p += 1;
            obj = true;
        }
        let mut prep = false;
        while PREPS.contains(&at(k, p)) {
            p += 1;
            prep = true;
        }
        if ARTICLES.contains(&at(k, p)) {
            p += 1;
        }
        // "make a list of groceries" and "do the dishes" are ordinary sentences: a verb needs its "it/this" or an "as/in"
        if obj || prep || at(k, j) == "use" {
            if let Some(end) = target_chain(k, p, &mut d) {
                return Some((d, end));
            }
        }
    }
    // "email mode", "formal tone", "list mode": a target and a word that says it is a setting
    if let Some((e, end, true)) = target(k, j) {
        d.set(e);
        return Some((d, end));
    }
    // "as a list", "in bullet points"
    if bare && matches!(at(k, j), "as" | "in" | "into") {
        let p = j + 1 + usize::from(ARTICLES.contains(&at(k, j + 1)));
        if let Some(end) = target_chain(k, p, &mut d) {
            return Some((d, end));
        }
    }
    None
}

fn merge(into: &mut Directive, d: Directive) {
    into.styling = d.styling.or(into.styling);
    into.structure = d.structure.or(into.structure);
    into.context = d.context.or(into.context);
    into.numbered |= d.numbered;
}

/// Takes spoken commands off the start and the end of `raw`. Returns them and the text that remains.
/// Commands in the middle of a sentence are never obeyed: they are speech.
pub fn extract_directive(raw: &str) -> (Directive, String) {
    let k = tokens(raw);
    let mut directive = Directive::default();
    let mut i = 0;
    while let Some((d, end)) = command(&k, i, true) {
        merge(&mut directive, d);
        i = end;
    }
    // the end: a command whose last word is the last word (or is followed only by "please")
    let n = k.len();
    let mut body_end = n;
    for p in i.max(n.saturating_sub(14))..n {
        let prev = if p > i { at(&k, p - 1) } else { "" };
        if matches!(prev, "should" | "would" | "could" | "will" | "can" | "must" | "might" | "i" | "we" | "they" | "he" | "she" | "also" | "not" | "never" | "dont" | "don't" | "wont" | "won't" | "to") {
            continue;
        }
        // "she shared the recipe as a list" is a sentence; "... okay as a list" is a command
        let bare_ok = p == i || (p > 0 && k[p - 1].marked) || skip_leads(&k, p) > p;
        if let Some((d, mut end)) = command(&k, p, bare_ok) {
            while end < n && POLITE.contains(&at(&k, end)) {
                end += 1;
            }
            if end == n {
                merge(&mut directive, d);
                body_end = p;
                break;
            }
        }
    }
    if directive.is_empty() {
        return (directive, raw.trim().to_string());
    }
    let from = if i == 0 { 0 } else { k[i - 1].end };
    let to = if body_end <= i { from } else { k[body_end - 1].end };
    let mut text = raw[from..to].trim_start_matches(|c: char| !c.is_alphanumeric()).trim_end().trim_end_matches([',', ';', ':']).to_string();
    if let Some(first) = text.chars().next() {
        if first.is_lowercase() {
            text = first.to_uppercase().collect::<String>() + &text[first.len_utf8()..];
        }
    }
    (directive, text)
}

/// "- milk\n- eggs" -> "1. milk\n2. eggs" for a "numbered list".
pub fn number_list(text: &str) -> String {
    let mut n = 0;
    text.split('\n')
        .map(|l| match l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            Some(rest) => {
                n += 1;
                format!("{n}. {rest}")
            }
            None => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_commands_can_be_switched_off() {
        assert!(!CleanupStyle::decode("formal,prose,general,novoice").is_voice_on());
        assert!(CleanupStyle::decode("formal,prose,general").is_voice_on());
    }

    #[test]
    fn control_line_is_exactly_what_the_model_was_trained_on() {
        assert_eq!(CleanupStyle::default().control_line(), "[Styling: semi-formal] [Structure: prose] [Context: general]");
        let s = CleanupStyle { styling: Styling::Formal, structure: Structure::Lists, context: Context::Email, ..Default::default() };
        assert_eq!(s.control_line(), "[Styling: formal] [Structure: lists] [Context: email]");
    }

    #[test]
    fn encode_and_decode_round_trip_and_tolerate_garbage() {
        let s = CleanupStyle { styling: Styling::Casual, structure: Structure::Lists, context: Context::Email, ..Default::default() };
        assert_eq!(CleanupStyle::decode(&s.encode()), s);
        assert_eq!(CleanupStyle::decode(""), CleanupStyle::default());
        assert_eq!(CleanupStyle::decode("shouty,wild"), CleanupStyle::default());
        assert_eq!(Styling::parse("Semi Formal"), Some(Styling::SemiFormal));
    }

    #[test]
    fn directives_at_the_start_change_the_style_and_are_removed() {
        let (d, rest) = extract_directive("Email mode. hey sarah just following up on the proposal");
        assert_eq!(d.context, Some(Context::Email));
        assert_eq!(rest, "Hey sarah just following up on the proposal");
        let (d, rest) = extract_directive("make it formal, i cannot attend tomorrow");
        assert_eq!(d.styling, Some(Styling::Formal));
        assert_eq!(rest, "I cannot attend tomorrow");
        let (d, rest) = extract_directive("casual mode as a list. milk eggs and bread");
        assert_eq!((d.styling, d.structure), (Some(Styling::Casual), Some(Structure::Lists)));
        assert_eq!(rest, "Milk eggs and bread");
    }

    #[test]
    fn ordinary_sentences_are_left_alone() {
        for text in ["Email John about the meeting", "we should write this as an email later", "The list mode of the app is broken", "make it formal"] {
            let (d, rest) = extract_directive(text);
            if text == "make it formal" {
                assert_eq!((d.styling, rest.as_str()), (Some(Styling::Formal), ""));
            } else {
                assert!(d.is_empty(), "{text}");
                assert_eq!(rest, text);
            }
        }
    }

    #[test]
    fn lists_and_emails_need_the_whole_text() {
        assert!(!CleanupStyle::default().needs_whole_text());
        assert!(CleanupStyle { structure: Structure::Lists, ..Default::default() }.needs_whole_text());
        assert!(CleanupStyle { context: Context::Email, ..Default::default() }.needs_whole_text());
    }

    #[test]
    fn commands_at_the_start_or_end_are_obeyed_and_removed() {
        let lists = Some(Structure::Lists);
        for (said, want_structure, want_text) in [
            ("write it as a list okay so the first thing to do is fix it second is to test it", lists, "Okay so the first thing to do is fix it second is to test it"),
            ("Please make this a list. milk eggs and bread", lists, "Milk eggs and bread"),
            ("okay so can you put this in bullet points the plan is a b and c", lists, "The plan is a b and c"),
            ("turn this into bullet points we need milk eggs and bread", lists, "We need milk eggs and bread"),
            ("I want this as a numbered list buy milk then buy eggs", lists, "Buy milk then buy eggs"),
            ("give me this as a list apples oranges pears", lists, "Apples oranges pears"),
            ("buy milk eggs and bread make it a list", lists, "Buy milk eggs and bread"),
            ("buy milk eggs and bread. Put that in bullet points please", lists, "Buy milk eggs and bread."),
            ("buy milk eggs and bread and as a list", lists, "Buy milk eggs and bread"),
            ("format this as a list: milk, eggs", lists, "Milk, eggs"),
            ("use bullet points the app needs three things", lists, "The app needs three things"),
            ("make it as a paragraph first this then that", Some(Structure::Prose), "First this then that"),
        ] {
            let (d, text) = extract_directive(said);
            assert_eq!(d.structure, want_structure, "{said}");
            assert_eq!(text, want_text, "{said}");
        }
        let (d, text) = extract_directive("make it more formal i cannot come tomorrow");
        assert_eq!((d.styling, text.as_str()), (Some(Styling::Formal), "I cannot come tomorrow"));
        let (d, text) = extract_directive("i cannot come tomorrow could you make that formal");
        assert_eq!((d.styling, text.as_str()), (Some(Styling::Formal), "I cannot come tomorrow"));
        let (d, _) = extract_directive("write this as an email and make it formal hi dana thanks");
        assert_eq!((d.context, d.styling), (Some(Context::Email), Some(Styling::Formal)));
        assert!(extract_directive("steps to fix it").0.is_empty());
        let (d, _) = extract_directive("make it a numbered list one two three");
        assert!(d.numbered && d.structure == Some(Structure::Lists));
    }

    #[test]
    fn ordinary_prose_is_never_a_command() {
        for said in [
            "I wrote it as a list yesterday",
            "she shared the recipe as a list",
            "Email John about the meeting tomorrow",
            "we should write this as an email",
            "we should write this as an email later",
            "make a list of the things to buy",
            "the list mode of the app is broken",
            "I like bullet points in slides",
            "do the dishes before dinner",
            "he wants it formal",
            "the steps to reproduce are in the ticket",
            "send it to the team in a formal way tomorrow",
            "can you check the list",
            "that was a casual conversation",
        ] {
            let (d, text) = extract_directive(said);
            assert!(d.is_empty(), "{said}");
            assert_eq!(text, said);
        }
    }
}
