//! Dictation history: text only, never audio. Newest first, capped, kept for a chosen number of
//! days (0 keeps nothing on disk), stored one JSON object per line in an owner-only file that is
//! rewritten atomically. The storage rules follow Hex's `history.rs`
//! (https://github.com/anomalyco/hex, MIT; see THIRD_PARTY_NOTICES.md).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

const MAX_ENTRIES: usize = 1000;
const MAX_BYTES: usize = 2 << 20;
const DAY: u64 = 86_400;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Entry {
    /// Unix seconds.
    pub at: u64,
    pub text: String,
    /// Some(true): cleaned by rules only (the model was off, missing or skipped for memory);
    /// Some(false): polished by the model; None: saved before this was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub basic: Option<bool>,
}

pub struct History {
    path: Option<PathBuf>,
    keep_days: u32,
    /// Newest first.
    entries: Vec<Entry>,
    /// Entries this instance removed: a merge with the file (another instance wrote it too) must not bring them back.
    deleted: std::collections::HashSet<(u64, String)>,
    /// Entries the file had when we last read or wrote it: one missing from it now was deleted by another instance.
    synced: std::collections::HashSet<(u64, String)>,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Default for History {
    fn default() -> Self {
        History::in_memory()
    }
}

impl History {
    pub fn default_path() -> Option<PathBuf> {
        directories::ProjectDirs::from("io.github", "voicio", "voicio").map(|d| d.data_dir().join("history.jsonl"))
    }

    /// Loads (and prunes) the saved history. A damaged line is skipped; a damaged file is kept aside.
    pub fn load(path: Option<PathBuf>, keep_days: u32) -> History {
        let mut entries = Vec::new();
        if let (Some(p), 0) = (path.as_ref(), keep_days) {
            let _ = std::fs::remove_file(p); // "0 keeps nothing on disk": also what an older setting left behind
        }
        if let Some(p) = path.as_ref().filter(|_| keep_days > 0) {
            if let Ok(text) = std::fs::read_to_string(p) {
                let mut bad = 0;
                for line in text.lines().filter(|l| !l.trim().is_empty()) {
                    match serde_json::from_str::<Entry>(line) {
                        Ok(e) => entries.push(e),
                        Err(_) => bad += 1,
                    }
                }
                if bad > 0 {
                    crate::durable::set_aside(p);
                }
            }
        }
        entries.reverse(); // the file is oldest first; same-second entries keep their order
        let synced = entries.iter().map(|e| (e.at, e.text.clone())).collect();
        let mut h = History { path, keep_days, entries, deleted: Default::default(), synced };
        if h.prune(now()) {
            h.save();
        }
        h
    }

    pub fn in_memory() -> History {
        History { path: None, keep_days: 0, entries: Vec::new(), deleted: Default::default(), synced: Default::default() }
    }

    /// Applies retention. Returns whether anything was dropped.
    fn prune(&mut self, now: u64) -> bool {
        let before = self.entries.len();
        if self.keep_days > 0 {
            let oldest = now.saturating_sub(self.keep_days as u64 * DAY);
            self.entries.retain(|e| e.at >= oldest);
        }
        self.entries.truncate(MAX_ENTRIES);
        let mut bytes = 0;
        let keep = self.entries.iter().take_while(|e| {
            bytes += e.text.len();
            bytes <= MAX_BYTES
        }).count();
        self.entries.truncate(keep);
        self.entries.len() != before
    }

    pub fn set_keep_days(&mut self, days: u32) {
        self.keep_days = days;
        if days == 0 {
            if let Some(p) = &self.path {
                let _ = std::fs::remove_file(p);
            }
        } else {
            self.prune(now());
            self.save();
        }
    }

    pub fn add(&mut self, text: &str) {
        self.add_at(text, now());
    }

    /// Adds a dictation just made; `basic` marks one that only got rule-based clean-up.
    pub fn add_marked(&mut self, text: &str, basic: bool) {
        self.add(text);
        if let Some(e) = self.entries.first_mut().filter(|e| e.text == text.trim()) {
            e.basic = Some(basic);
            self.save();
        }
    }

    /// Adds a dictation made at `at` (Unix seconds), as the newest entry.
    pub fn add_at(&mut self, text: &str, at: u64) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        self.entries.insert(0, Entry { at, text: text.to_string(), ..Default::default() });
        self.prune(now());
        self.save();
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.entries.len() {
            let e = self.entries.remove(index);
            self.deleted.insert((e.at, e.text));
            self.save();
        }
    }

    pub fn clear(&mut self) {
        self.merge_from_disk(); // so entries another instance wrote are cleared too
        self.deleted.extend(self.entries.drain(..).map(|e| (e.at, e.text)));
        self.save();
    }

    /// Entries whose text contains every word of `query` (case-insensitive), newest first, with
    /// their position in the full list.
    pub fn search(&self, query: &str) -> Vec<(usize, &Entry)> {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        self.entries
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                let text = e.text.to_lowercase();
                words.iter().all(|w| text.contains(w))
            })
            .collect()
    }

    /// Drops entries older than the retention; call now and then while the daemon runs.
    #[allow(dead_code)]
    pub fn expire(&mut self) {
        if self.prune(now()) {
            self.save();
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Adds what another instance (the settings window or the agent) wrote since we last looked.
    fn merge_from_disk(&mut self) {
        let Some(path) = self.path.as_ref().filter(|_| self.keep_days > 0) else { return };
        let Ok(text) = std::fs::read_to_string(path) else { return };
        let on_disk: Vec<Entry> = text.lines().filter_map(|l| serde_json::from_str::<Entry>(l).ok()).collect();
        let disk_keys: std::collections::HashSet<(u64, String)> = on_disk.iter().map(|e| (e.at, e.text.clone())).collect();
        let synced = &self.synced;
        self.entries.retain(|e| { let k = (e.at, e.text.clone()); disk_keys.contains(&k) || !synced.contains(&k) });
        let have: std::collections::HashSet<(u64, String)> = self.entries.iter().map(|e| (e.at, e.text.clone())).collect();
        let mut extra = on_disk;
        extra.reverse(); // the file is oldest first
        extra.retain(|e| {
            let k = (e.at, e.text.clone());
            !have.contains(&k) && !self.deleted.contains(&k)
        });
        if !extra.is_empty() {
            self.entries.extend(extra);
            self.entries.sort_by(|a, b| b.at.cmp(&a.at)); // stable: same-second entries keep their order
        }
    }

    /// Under an advisory lock: re-read the file, merge, prune, write atomically.
    fn save(&mut self) {
        let Some(path) = self.path.clone().filter(|_| self.keep_days > 0) else { return };
        let _ = crate::durable::private_dir(path.parent().unwrap_or(std::path::Path::new(".")));
        let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(path.with_extension("lock"));
        if let Ok(l) = &lock {
            let _ = l.lock(); // released when `lock` drops
        }
        self.merge_from_disk();
        self.prune(now());
        let mut text = String::new();
        for e in self.entries.iter().rev() {
            if let Ok(line) = serde_json::to_string(e) {
                text.push_str(&line);
                text.push('\n');
            }
        }
        if let Err(e) = crate::durable::write(&path, text.as_bytes()) {
            eprintln!("voicio: could not save the history: {e}");
        }
        self.synced = self.entries.iter().map(|e| (e.at, e.text.clone())).collect();
    }
}

/// "just now", "5 min ago", "3 h ago", "yesterday", "4 days ago", or "long ago".
pub fn ago(at: u64, now: u64) -> String {
    let s = now.saturating_sub(at);
    match s {
        0..=44 => "just now".into(),
        45..=3599 => format!("{} min ago", (s / 60).max(1)),
        3600..=86_399 => format!("{} h ago", s / 3600),
        86_400..=172_799 => "yesterday".into(),
        172_800..=2_591_999 => format!("{} days ago", s / 86_400),
        _ => "long ago".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("voicio-hist-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d.join("history.jsonl")
    }

    #[test]
    fn basic_clean_up_mark_survives_a_restart() {
        let p = temp("basic");
        let mut h = History::load(Some(p.clone()), 30);
        h.add_marked("rules only", true);
        h.add_marked("polished", false);
        let h = History::load(Some(p), 30);
        let found = h.search("");
        assert!(found[0].1.basic == Some(false) && found[1].1.basic == Some(true));
    }

    #[test]
    fn entries_survive_a_restart_newest_first() {
        let p = temp("restart");
        let mut h = History::load(Some(p.clone()), 30);
        h.add("first");
        h.add("second");
        let h2 = History::load(Some(p), 30);
        assert_eq!(h2.search("").iter().map(|(_, e)| e.text.as_str()).collect::<Vec<_>>(), ["second", "first"]);
    }

    #[test]
    fn zero_days_keeps_nothing_on_disk() {
        let p = temp("zero");
        let mut h = History::load(Some(p.clone()), 0);
        h.add("secret");
        assert_eq!(h.len(), 1, "still shown while Voicio runs");
        assert!(!p.exists(), "but never written");
    }

    #[test]
    fn two_instances_writing_the_same_file_lose_nothing() {
        let p = temp("two");
        let mut ui = History::load(Some(p.clone()), 30);
        let mut agent = History::load(Some(p.clone()), 30);
        agent.add_at("from the agent", now());
        ui.add_at("from the window", now() + 1);
        agent.add_at("agent again", now() + 2);
        let all = History::load(Some(p.clone()), 30);
        assert_eq!(all.len(), 3);
        ui.remove(0); // "from the window" is gone for good, even though the agent still has it on disk
        agent.add_at("later", now() + 3);
        let texts: Vec<String> = History::load(Some(p), 30).search("").iter().map(|(_, e)| e.text.clone()).collect();
        assert_eq!(texts.len(), 4 - 1);
        assert!(!texts.contains(&"from the window".to_string()));
    }

    #[test]
    fn zero_days_deletes_an_old_file_on_load_and_expire_prunes_while_running() {
        let p = temp("expire");
        std::fs::write(&p, "{\"at\":1,\"text\":\"old\"}\n").unwrap();
        History::load(Some(p.clone()), 0);
        assert!(!p.exists());
        let mut h = History::load(Some(p.clone()), 7);
        h.entries.push(Entry { at: 1, text: "ancient".into(), ..Default::default() });
        h.add("fresh");
        h.entries.push(Entry { at: 2, text: "ancient2".into(), ..Default::default() });
        h.expire();
        assert_eq!(h.len(), 1);
    }

    #[test]
    fn old_entries_are_pruned_and_the_list_is_capped() {
        let mut h = History { path: None, keep_days: 7, entries: vec![], deleted: Default::default(), synced: Default::default() };
        h.entries.push(Entry { at: 100 * DAY, text: "new".into(), ..Default::default() });
        h.entries.push(Entry { at: 10 * DAY, text: "old".into(), ..Default::default() });
        assert!(h.prune(100 * DAY + 5));
        assert_eq!(h.len(), 1);
        h.keep_days = 0;
        for i in 0..MAX_ENTRIES + 20 {
            h.entries.push(Entry { at: i as u64, text: "x".into(), ..Default::default() });
        }
        h.prune(0);
        assert_eq!(h.len(), MAX_ENTRIES);
    }

    #[test]
    fn search_matches_all_words_in_any_order_ignoring_case() {
        let mut h = History::in_memory();
        h.add("Send the Report to Priya");
        h.add("buy milk");
        assert_eq!(h.search("priya report").len(), 1);
        assert_eq!(h.search("MILK")[0].1.text, "buy milk");
        assert!(h.search("nothing here").is_empty());
    }

    #[test]
    fn a_damaged_file_is_set_aside_and_the_app_starts_empty() {
        let p = temp("damaged");
        std::fs::write(&p, "{{{not json\n???\n").unwrap();
        let h = History::load(Some(p.clone()), 30);
        assert_eq!(h.len(), 0);
        assert!(!p.exists());
    }

    #[test]
    fn relative_times_read_naturally() {
        assert_eq!(ago(100, 110), "just now");
        assert_eq!(ago(0, 300), "5 min ago");
        assert_eq!(ago(0, 7200), "2 h ago");
        assert_eq!(ago(0, 100_000), "yesterday");
        assert_eq!(ago(0, 400_000), "4 days ago");
    }
}
