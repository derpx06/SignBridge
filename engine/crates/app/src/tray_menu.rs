//! What the tray icon's menu (and the GNOME panel indicator's, over D-Bus) says: a pure model.
//! `build` turns (status, recent dictations, update state) into menu items; the Slint tray and the
//! D-Bus API only render and forward them, so the ordering, truncation and privacy rules are tested here.
//!
//! Privacy: recents come from the history store and nowhere else; with history off (kept 0 days) the
//! menu shows no dictated text at all.

use crate::update::UpdateState;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

pub const RECENT_MAX: usize = 8;
const PREVIEW_CHARS: usize = 44;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    Ready,
    Listening,
    Tidying,
    Loading,
    Paused,
    Problem,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Ready => "Ready",
            Status::Listening => "Listening…",
            Status::Tidying => "Tidying…",
            Status::Loading => "Loading models…",
            Status::Paused => "Paused",
            Status::Problem => "Needs attention",
        }
    }

    /// The icon variant (matches the pill: idle, listening, tidying amber, problem coral).
    pub fn icon(self) -> &'static str {
        match self {
            Status::Listening => "listening",
            Status::Tidying => "finishing",
            Status::Problem => "problem",
            _ => "idle",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Toggle,
    Cancel,
    CopyLast,
    CopyRecent(usize),
    OpenWindow,
    OpenHistory,
    OpenSettings,
    Pause,
    Resume,
    CheckNow,
    ReleaseNotes(String),
    /// Start or stop meeting notes.
    Meeting,
    /// Open the Meetings page of the app window.
    OpenMeetings,
    Quit,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Item {
    /// Text only (status, headings, the update line).
    Info(String),
    Action { title: String, act: Act, enabled: bool },
    Sep,
}

pub struct Input {
    /// The agent's phase: idle | listening | finishing.
    pub state: String,
    /// The speech models are being loaded right now.
    pub loading: bool,
    /// The first health problem, in plain words.
    pub problem: Option<String>,
    pub paused: bool,
    /// Meeting notes are being recorded.
    pub meeting: bool,
    /// History is kept (days > 0). Off: no dictated text is shown anywhere in the menu.
    pub history_on: bool,
    /// Newest first, full text (this module truncates).
    pub recents: Vec<String>,
    pub version: String,
    pub update: UpdateState,
}

pub fn status(i: &Input) -> Status {
    match i.state.as_str() {
        "listening" => Status::Listening,
        "finishing" => Status::Tidying,
        _ if i.problem.is_some() => Status::Problem,
        _ if i.paused => Status::Paused,
        _ if i.loading => Status::Loading,
        _ => Status::Ready,
    }
}

/// One line, whitespace collapsed, at most `max` characters (ending in an ellipsis when cut).
pub fn preview(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let cut: String = line.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

pub fn update_line(u: &UpdateState) -> String {
    match u {
        UpdateState::Unknown => "Updates: not checked".into(),
        UpdateState::Checking => "Checking for updates…".into(),
        UpdateState::UpToDate => "You're up to date".into(),
        UpdateState::Available { version, .. } => format!("Version {version} available"),
        UpdateState::Failed => "Couldn't check for updates".into(),
    }
}

pub fn build(i: &Input) -> Vec<Item> {
    let st = status(i);
    let active = matches!(st, Status::Listening | Status::Tidying);
    let act = |title: &str, act: Act, enabled: bool| Item::Action { title: title.into(), act, enabled };
    let mut out = Vec::new();

    out.push(Item::Info(match (&i.problem, st) {
        (Some(p), Status::Problem) => format!("Voicio: {} · {}", st.label(), preview(p, 60)),
        _ => format!("Voicio: {}", st.label()),
    }));
    out.push(Item::Sep);

    out.push(act(
        if st == Status::Listening { "Stop dictation" } else { "Start dictation" },
        Act::Toggle,
        st != Status::Tidying && st != Status::Paused,
    ));
    if active {
        out.push(act("Cancel", Act::Cancel, true));
    }
    out.push(act(if i.meeting { "Stop meeting notes" } else { "Start meeting notes" }, Act::Meeting, !active));
    out.push(act("Meeting notes…", Act::OpenMeetings, true));
    out.push(Item::Sep);

    out.push(Item::Info("Recent dictations".into()));
    if !i.history_on {
        out.push(Item::Info("History is off — turn it on in Settings".into()));
    } else if i.recents.is_empty() {
        out.push(Item::Info("Nothing yet".into()));
    } else {
        out.push(act("Copy last", Act::CopyLast, true));
        for (n, text) in i.recents.iter().take(RECENT_MAX).enumerate() {
            out.push(act(&preview(text, PREVIEW_CHARS), Act::CopyRecent(n), true));
        }
    }
    out.push(Item::Sep);

    out.push(act("Open Voicio", Act::OpenWindow, true));
    out.push(act("History", Act::OpenHistory, true));
    out.push(act("Settings…", Act::OpenSettings, true));
    out.push(if i.paused { act("Resume dictation", Act::Resume, true) } else { act("Pause dictation", Act::Pause, true) });
    out.push(Item::Sep);

    out.push(Item::Info(format!("Voicio {} · {}", i.version, update_line(&i.update))));
    if let UpdateState::Available { url, .. } = &i.update {
        out.push(act("Release notes…", Act::ReleaseNotes(url.clone()), true));
    }
    out.push(act("Check for updates now", Act::CheckNow, i.update != UpdateState::Checking));
    out.push(Item::Sep);
    out.push(act("Quit Voicio", Act::Quit, true));
    out
}

// ---- state shared with the D-Bus thread (the UI thread owns the history; the extension reads this) ----

static RECENTS: Mutex<Vec<String>> = Mutex::new(Vec::new());
static PAUSED: AtomicBool = AtomicBool::new(false);
static MEETING: AtomicBool = AtomicBool::new(false);

/// The agent publishes whether meeting notes are recording (menus and D-Bus read it).
pub fn set_meeting(on: bool) {
    MEETING.store(on, Ordering::SeqCst);
}

pub fn meeting() -> bool {
    MEETING.load(Ordering::SeqCst)
}

/// The UI thread publishes what the menus may show (empty when history is off). Nothing else keeps text.
pub fn publish_recents(recents: Vec<String>) {
    *RECENTS.lock().unwrap_or_else(|e| e.into_inner()) = recents;
}

#[cfg(target_os = "linux")]
pub fn recents() -> Vec<String> {
    RECENTS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn recent(index: usize) -> Option<String> {
    RECENTS.lock().unwrap_or_else(|e| e.into_inner()).get(index).cloned()
}

pub fn set_paused(on: bool) {
    PAUSED.store(on, Ordering::SeqCst);
}

pub fn paused() -> bool {
    PAUSED.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> Input {
        Input { state: "idle".into(), loading: false, problem: None, paused: false, meeting: false, history_on: true, recents: vec![], version: "0.9.0".into(), update: UpdateState::Unknown }
    }

    fn titles(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .filter_map(|i| match i {
                Item::Info(t) => Some(t.clone()),
                Item::Action { title, .. } => Some(title.clone()),
                Item::Sep => None,
            })
            .collect()
    }

    #[test]
    fn status_priority() {
        let mut i = input();
        assert_eq!(status(&i), Status::Ready);
        i.loading = true;
        assert_eq!(status(&i), Status::Loading);
        i.paused = true;
        assert_eq!(status(&i), Status::Paused);
        i.problem = Some("No microphone".into());
        assert_eq!(status(&i), Status::Problem);
        i.state = "finishing".into();
        assert_eq!(status(&i), Status::Tidying, "an active dictation outranks a problem");
        i.state = "listening".into();
        assert_eq!(status(&i), Status::Listening);
        assert_eq!(Status::Problem.icon(), "problem");
        assert_eq!(Status::Tidying.icon(), "finishing");
    }

    #[test]
    fn previews_are_one_short_line() {
        assert_eq!(preview("hello\n  world\tagain", 44), "hello world again");
        let long = "word ".repeat(30);
        let p = preview(&long, 20);
        assert_eq!(p.chars().count(), 20);
        assert!(p.ends_with('…') && !p.contains('\n'));
        assert_eq!(preview("naïve-café-über-😀😀😀😀😀😀", 12).chars().count(), 12, "cuts on characters, never bytes");
        assert_eq!(preview("short", 44), "short");
    }

    #[test]
    fn recents_keep_their_order_and_cap() {
        let mut i = input();
        i.recents = (0..12).map(|n| format!("dictation {n}")).collect();
        let items = build(&i);
        let copies: Vec<(&str, usize)> = items
            .iter()
            .filter_map(|it| match it {
                Item::Action { title, act: Act::CopyRecent(n), .. } => Some((title.as_str(), *n)),
                _ => None,
            })
            .collect();
        assert_eq!(copies.len(), RECENT_MAX);
        assert_eq!(copies[0], ("dictation 0", 0), "newest first");
        assert_eq!(copies[7], ("dictation 7", 7));
        let t = titles(&items);
        let last = t.iter().position(|x| x == "Copy last").unwrap();
        assert_eq!(t[last + 1], "dictation 0", "'Copy last' sits right above the list");
    }

    #[test]
    fn history_off_shows_no_text() {
        let mut i = input();
        i.recents = vec!["my secret".into()];
        i.history_on = false;
        let t = titles(&build(&i));
        assert!(t.contains(&"History is off — turn it on in Settings".to_string()));
        assert!(!t.iter().any(|x| x.contains("secret")) && !t.contains(&"Copy last".to_string()));
        i.history_on = true;
        i.recents.clear();
        let t = titles(&build(&i));
        assert!(t.contains(&"Nothing yet".to_string()) && !t.contains(&"Copy last".to_string()));
    }

    #[test]
    fn start_stop_and_pause_follow_the_state() {
        let start = |i: &Input| build(i).into_iter().find_map(|it| match it {
            Item::Action { title, act: Act::Toggle, enabled } => Some((title, enabled)),
            _ => None,
        });
        let mut i = input();
        assert_eq!(start(&i), Some(("Start dictation".into(), true)));
        i.state = "listening".into();
        assert_eq!(start(&i), Some(("Stop dictation".into(), true)));
        assert!(build(&i).iter().any(|it| matches!(it, Item::Action { act: Act::Cancel, .. })));
        i.state = "finishing".into();
        assert_eq!(start(&i).map(|s| s.1), Some(false));
        i.state = "idle".into();
        i.paused = true;
        assert_eq!(start(&i).map(|s| s.1), Some(false));
        assert!(build(&i).iter().any(|it| matches!(it, Item::Action { act: Act::Resume, .. })));
        assert!(!build(&i).iter().any(|it| matches!(it, Item::Action { act: Act::Pause, .. })));
    }

    #[test]
    fn update_lines_and_release_notes() {
        let mut i = input();
        assert!(titles(&build(&i)).contains(&"Voicio 0.9.0 · Updates: not checked".to_string()));
        i.update = UpdateState::UpToDate;
        assert!(titles(&build(&i)).contains(&"Voicio 0.9.0 · You're up to date".to_string()));
        i.update = UpdateState::Available { version: "0.10.0".into(), url: "https://github.com/derpx06/voicio/releases/tag/v0.10.0".into() };
        let items = build(&i);
        assert!(titles(&items).contains(&"Voicio 0.9.0 · Version 0.10.0 available".to_string()));
        assert!(items.iter().any(|it| matches!(it, Item::Action { act: Act::ReleaseNotes(u), .. } if u.ends_with("v0.10.0"))));
        i.update = UpdateState::Checking;
        assert!(build(&i).iter().any(|it| matches!(it, Item::Action { act: Act::CheckNow, enabled: false, .. })));
    }

    #[test]
    fn menu_never_starts_or_ends_with_a_separator_or_doubles_one() {
        for history_on in [true, false] {
            for state in ["idle", "listening"] {
                let mut i = input();
                i.history_on = history_on;
                i.state = state.into();
                i.recents = vec!["a".into()];
                let items = build(&i);
                assert_ne!(items.first(), Some(&Item::Sep));
                assert_ne!(items.last(), Some(&Item::Sep));
                assert!(!items.windows(2).any(|w| w[0] == Item::Sep && w[1] == Item::Sep));
                assert!(items.iter().filter(|i| **i == Item::Sep).count() <= 5, "the Slint menu has six groups");
            }
        }
    }
}
