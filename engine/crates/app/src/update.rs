//! Opt-in update check. Nothing here runs unless the user turned "Check for updates" on in Settings or
//! clicked "Check for updates now": one plain HTTPS GET of the project's release feed, from this agent
//! process (never the speech worker). It only reports; it never downloads or installs anything, and the
//! user opens the release page themselves. The last answer is cached on disk; failures back off.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Duration;

/// The one place the feed lives. Derived from the extension's metadata.json `url`
/// (https://github.com/derpx06/voicio); RELEASING.md names no other. Change it here if the project moves.
pub const RELEASES_API: &str = "https://api.github.com/repos/derpx06/voicio/releases/latest";
/// Where "Release notes" opens when the feed gave no page of its own.
pub const RELEASES_PAGE: &str = "https://github.com/derpx06/voicio/releases";
/// A release page must live under this prefix: the feed is not trusted to send the browser anywhere else.
const RELEASE_PREFIX: &str = "https://github.com/derpx06/voicio/";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

const DAY: u64 = 86_400;
/// A manual "Check now" may repeat this often (a click never hammers the server).
const MANUAL_GAP: u64 = 20;

#[derive(Clone, PartialEq, Debug, Default)]
pub enum UpdateState {
    /// No answer yet (never checked, or the automatic check is off).
    #[default]
    Unknown,
    Checking,
    UpToDate,
    Available { version: String, url: String },
    Failed,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Cache {
    /// Unix seconds of the last answer (success).
    pub checked_at: u64,
    pub latest: String,
    pub url: String,
    /// Failures in a row, for the backoff.
    pub failures: u32,
    /// No automatic attempt before this time.
    pub next_try: u64,
    /// The last attempt of any kind (manual clicks are spaced from it).
    pub last_try: u64,
}

impl Cache {
    fn path() -> Option<std::path::PathBuf> {
        directories::ProjectDirs::from("io.github", "voicio", "voicio").map(|d| d.data_dir().join("update.json"))
    }

    pub fn load() -> Cache {
        Cache::path().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    fn save(&self) {
        if let Some(p) = Cache::path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let _ = serde_json::to_string(self).map(|t| std::fs::write(p, t));
        }
    }

    /// What the cache says right now (no network).
    pub fn state(&self, current: &str) -> UpdateState {
        if self.latest.is_empty() {
            UpdateState::Unknown
        } else if newer(&self.latest, current) {
            UpdateState::Available { version: self.latest.trim_start_matches('v').to_string(), url: self.url.clone() }
        } else {
            UpdateState::UpToDate
        }
    }
}

/// `1.2.10` > `1.2.9`; a leading `v` and a `-beta` style suffix are ignored; anything unparsable is "not newer".
pub fn newer(latest: &str, current: &str) -> bool {
    fn parts(v: &str) -> Option<Vec<u64>> {
        let core = v.trim().trim_start_matches('v').split(['-', '+']).next()?;
        core.split('.').map(|p| p.parse().ok()).collect()
    }
    match (parts(latest), parts(current)) {
        (Some(mut a), Some(mut b)) => {
            let n = a.len().max(b.len());
            a.resize(n, 0);
            b.resize(n, 0);
            a > b
        }
        _ => false,
    }
}

/// (tag, release page) from the GitHub "latest release" JSON. Drafts and pre-releases are not offered.
pub fn parse_release(body: &str) -> Result<(String, String), String> {
    let v: serde_json::Value = serde_json::from_str(body).map_err(|e| format!("feed is not JSON: {e}"))?;
    if v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return Err("latest release is a draft or pre-release".into());
    }
    let tag = v["tag_name"].as_str().filter(|t| !t.is_empty() && t.len() < 40).ok_or("feed has no tag_name")?;
    let url = v["html_url"].as_str().filter(|u| u.starts_with(RELEASE_PREFIX)).unwrap_or(RELEASES_PAGE);
    Ok((tag.to_string(), url.to_string()))
}

/// The backoff after `failures` misses in a row: 15 min, 30 min, 1 h ... never more than a day.
pub fn backoff(failures: u32) -> u64 {
    (900u64 << failures.saturating_sub(1).min(7)).min(DAY)
}

/// One check. `fetch` returns the feed's body (injected, so tests need no network). A manual check
/// (`force`) ignores the backoff but not `MANUAL_GAP`. Returns the state to show.
pub fn check(now: u64, cache: &mut Cache, force: bool, current: &str, fetch: impl FnOnce() -> Result<String, String>) -> UpdateState {
    let gap = if force { MANUAL_GAP } else { 0 };
    if now < cache.next_try && !force || now < cache.last_try + gap {
        return cache.state(current); // too soon: show what we know
    }
    cache.last_try = now;
    match fetch().and_then(|body| parse_release(&body)) {
        Ok((tag, url)) => {
            cache.checked_at = now;
            cache.latest = tag;
            cache.url = url;
            cache.failures = 0;
            cache.next_try = now + DAY;
            cache.state(current)
        }
        Err(e) => {
            eprintln!("voicio: update check failed: {e}");
            cache.failures += 1;
            cache.next_try = now + backoff(cache.failures);
            UpdateState::Failed
        }
    }
}

fn http_get() -> Result<String, String> {
    let b = ureq::Agent::config_builder();
    #[cfg(not(target_os = "linux"))]
    let b = b.tls_config(ureq::tls::TlsConfig::builder().provider(ureq::tls::TlsProvider::NativeTls).build());
    let agent: ureq::Agent = b.timeout_connect(Some(Duration::from_secs(8))).timeout_global(Some(Duration::from_secs(15))).build().into();
    let mut resp = agent
        .get(RELEASES_API)
        .header("User-Agent", &format!("voicio/{CURRENT}"))
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    resp.body_mut().with_config().limit(256 << 10).read_to_string().map_err(|e| e.to_string())
}

/// What the menus show: shared between the UI thread (tray) and the D-Bus thread (GNOME extension).
static STATE: Mutex<UpdateState> = Mutex::new(UpdateState::Unknown);

pub fn state() -> UpdateState {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_state(s: UpdateState) {
    *STATE.lock().unwrap_or_else(|e| e.into_inner()) = s;
    crate::ui::refresh_tray();
}

/// Shows the cached answer without touching the network (startup).
pub fn load_cached() {
    let cache = Cache::load();
    if cache.checked_at != 0 {
        *STATE.lock().unwrap_or_else(|e| e.into_inner()) = cache.state(CURRENT);
    }
}

/// Runs one check on its own thread. `manual`: the user asked (Check now), so it ignores the backoff.
pub fn spawn_check(manual: bool) {
    static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if BUSY.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if manual {
        set_state(UpdateState::Checking);
    }
    let _ = std::thread::Builder::new().name("update-check".into()).spawn(move || {
        let mut cache = Cache::load();
        let before = cache.clone();
        let state = check(crate::history::now(), &mut cache, manual, CURRENT, http_get);
        if cache != before {
            cache.save();
        }
        set_state(state);
        BUSY.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

/// The opt-in background check: once now, then every six hours while the setting stays on. Idempotent.
pub fn start_auto() {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("update-auto".into()).spawn(|| loop {
        if crate::config::Config::load().check_updates {
            spawn_check(false); // honours the cache's next_try: a restart does not re-ask within a day
        }
        std::thread::sleep(Duration::from_secs(6 * 3600));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const FEED: &str = r#"{"tag_name":"v0.10.0","html_url":"https://github.com/derpx06/voicio/releases/tag/v0.10.0","draft":false,"prerelease":false}"#;

    #[test]
    fn versions_compare_numerically() {
        assert!(newer("v0.10.0", "0.9.0"));
        assert!(newer("1.2.10", "1.2.9"));
        assert!(!newer("0.9.0", "0.9.0"));
        assert!(!newer("0.8.9", "0.9.0"));
        assert!(newer("1.0", "0.9.9"));
        assert!(!newer("nightly", "0.9.0"));
        assert!(newer("0.9.1-beta", "0.9.0"));
    }

    #[test]
    fn a_newer_release_is_offered_and_cached() {
        let mut cache = Cache::default();
        let s = check(1000, &mut cache, false, "0.9.0", || Ok(FEED.into()));
        assert_eq!(s, UpdateState::Available { version: "0.10.0".into(), url: "https://github.com/derpx06/voicio/releases/tag/v0.10.0".into() });
        assert_eq!((cache.checked_at, cache.failures, cache.next_try), (1000, 0, 1000 + DAY));
        // within the day an automatic check does not even call the network
        let s = check(2000, &mut cache, false, "0.9.0", || panic!("no network within the day"));
        assert!(matches!(s, UpdateState::Available { .. }));
        // the same cache says "up to date" once we are on that version
        assert_eq!(cache.state("0.10.0"), UpdateState::UpToDate);
    }

    #[test]
    fn up_to_date_and_foreign_links() {
        let mut cache = Cache::default();
        assert_eq!(check(1000, &mut cache, true, "0.10.0", || Ok(FEED.into())), UpdateState::UpToDate);
        let evil = r#"{"tag_name":"v9.0.0","html_url":"https://evil.example/x"}"#;
        let mut c2 = Cache::default();
        match check(1000, &mut c2, true, "0.9.0", || Ok(evil.into())) {
            UpdateState::Available { url, .. } => assert_eq!(url, RELEASES_PAGE),
            other => panic!("{other:?}"),
        }
        assert!(parse_release(r#"{"tag_name":"v1","prerelease":true}"#).is_err());
        assert!(parse_release("<html>").is_err());
    }

    #[test]
    fn failures_back_off_and_a_manual_check_still_works() {
        let mut cache = Cache::default();
        assert_eq!(check(1000, &mut cache, false, "0.9.0", || Err("timeout".into())), UpdateState::Failed);
        assert_eq!(cache.next_try, 1000 + 900);
        // automatic: waits out the backoff; manual: allowed after the short gap
        assert_eq!(check(1100, &mut cache, false, "0.9.0", || panic!("backing off")), UpdateState::Unknown);
        assert_eq!(check(1030, &mut cache, true, "0.9.0", || Err("timeout".into())), UpdateState::Failed);
        assert_eq!(cache.failures, 2);
        assert_eq!(cache.next_try, 1030 + 1800);
        assert_eq!(check(1035, &mut cache, true, "0.9.0", || panic!("clicked twice in 20 s")), UpdateState::Unknown);
        assert_eq!(backoff(1), 900);
        assert_eq!(backoff(20), DAY);
        // recovery resets the count
        let s = check(100_000, &mut cache, true, "0.9.0", || Ok(FEED.into()));
        assert!(matches!(s, UpdateState::Available { .. }));
        assert_eq!(cache.failures, 0);
    }
}
