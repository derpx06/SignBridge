//! User settings in `config.toml` (Linux: ~/.config/voicio, macOS: ~/Library/Application
//! Support/io.github.voicio.voicio, Windows: %APPDATA%\voicio\voicio\config).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    /// Settings this version does not know (written by a newer one): kept, not dropped, when saved.
    #[serde(flatten)]
    pub unknown: std::collections::BTreeMap<String, toml::Value>,
    /// Unload the speech models after this many minutes without dictation.
    pub idle_unload_minutes: f64,
    /// Show the recognised words in the pill while speaking; off: the text appears after release.
    pub live_text: bool,
    /// Suppress steady background noise (fans, hum, hiss) before recognition.
    pub noise_reduction: bool,
    /// CPU use of the speech worker: "balanced" (default), "low" (fewest threads, slower partials) or "fast".
    pub cpu_mode: String,
    /// Polish the finished dictation with the cleanup model (fillers, punctuation, numbers).
    pub cleanup: bool,
    /// Which cleanup model polishes the text: a catalog id ("s1-mini" by default; see `cleanup_model_id`).
    pub cleanup_model: String,
    /// How cleanup writes: "casual", "semi-casual", "semi-formal" (default) or "formal". The cleanup model
    /// was trained on exactly these, so nothing else is accepted. A spoken "make it formal" overrides it once.
    pub cleanup_styling: String,
    /// Obey spoken formatting instructions ("as a list", "make it formal"). Off: they are typed as words.
    pub voice_commands: bool,
    /// "auto" (default: prose, but a spoken list or email is laid out as one), "prose" (never) or "lists" (always whole-text).
    pub cleanup_structure: String,
    /// "general" (default) or "email" (greeting, body and sign-off laid out as an email).
    pub cleanup_context: String,
    /// Free-text writing instructions ("Use British spelling. Sign emails as Sam.") for the clean-up, at most
    /// 500 characters. General clean-up models read them; S1-mini gets the patterns it can apply as rules.
    pub cleanup_instructions: String,
    /// Treat the system as under memory pressure below this much available RAM.
    pub low_memory_mb: u64,
    /// Global shortcut on desktops where Voicio registers it itself (not GNOME: the extension does).
    pub shortcut: String,
    /// How the shortcut behaves: "hold" (listen only while it is held), "toggle" or "hold-or-tap".
    pub shortcut_mode: String,
    /// "When I say X, write Y": names, jargon, shortcuts. Applied to every finished dictation.
    pub replacements: Vec<crate::replacements::TextReplacement>,
    /// Days to keep dictated text on disk for the History page; 0 keeps it in memory only.
    pub history_days: u32,
    /// Ids of one-time upgrades already applied to this file (see `migrate`).
    pub migrations: Vec<String>,
    /// Model tier: "auto" (pick from this computer's memory and cores), "lite", "standard" or "quality".
    pub tier: String,
    /// The first-run setup has been completed (or skipped); false opens it again on the next start.
    pub onboarded: bool,
    /// Spoken language: "auto" or a code such as "en", "hi". Only the English models run today; the other
    /// packs of the Model library are stored and chosen here, and the engine will use them when it supports them.
    pub language: String,
    /// Id of the optional language pack chosen in the Model library ("" = the tier's English model).
    pub speech_pack: String,
    /// Optional cloud transcription provider id ("groq", "deepgram", ...; see providers/cloud-stt.json).
    /// Only the id is kept here; the API key lives in its own owner-only file (see `cloud.rs`).
    pub cloud_provider: String,
    /// The model of the provider in use ("" = its default); kept equal to `cloud_models[cloud_provider]`.
    pub cloud_model: String,
    /// The model chosen for each provider (provider id -> model id); a provider not listed uses its default.
    pub cloud_models: std::collections::BTreeMap<String, String>,
    /// When the cloud is used: "off" (default), "always" (every dictation; the on-device text is the
    /// fallback) or "fallback" (only when no on-device speech model is installed).
    pub cloud_mode: String,
    /// Azure only: the Speech resource's region ("westeurope") or its full host.
    pub cloud_region: String,
    /// Address of the custom OpenAI-compatible server (provider id "custom"), as typed; its key is in the 0600 key file.
    pub cloud_custom_url: String,
    /// Set only after the user accepted that provider's disclosure; it must equal `cloud_provider`.
    pub cloud_consented: String,
    /// Providers the user agreed to send recordings to (set when their key was added with the consent box
    /// ticked); `cloud_consented` is the one of these that is in use.
    pub cloud_consents: Vec<String>,
    /// Providers whose "Live" toggle is on (words stream in while speaking); off by default. Only ids whose
    /// provider has a live API (`cloud::Provider::live_supported`) take effect.
    pub cloud_live: Vec<String>,
    pub models_dir: Option<PathBuf>,
    /// Path to `voicio-engine`; default is next to this executable, then `PATH`.
    pub worker_path: Option<PathBuf>,
    /// Input device by name ("" = the system default).
    pub input_device: String,
    /// Pause media players (MPRIS) while dictating and resume them after. Opt-in.
    pub pause_media: bool,
    /// The pill's look: "ember" (default), "midnight", "aurora", "sakura", "mono", "paper", "auto" (follows the
    /// desktop's light/dark) or "custom" (from `pill_accent`). Anything else means Ember.
    pub pill_theme: String,
    /// "#RRGGBB", the accent of the "custom" pill theme.
    pub pill_accent: String,
    /// Opt-in: look for a newer Voicio release (one HTTPS request, at most daily; see update.rs). Off by default.
    pub check_updates: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            unknown: Default::default(),
            idle_unload_minutes: 30.0,
            live_text: true,
            noise_reduction: true,
            cpu_mode: "balanced".into(),
            cleanup: true,
            cleanup_model: "s1-mini".into(),
            cleanup_styling: "semi-formal".into(),
            voice_commands: true,
            cleanup_structure: "auto".into(),
            cleanup_context: "general".into(),
            cleanup_instructions: String::new(),
            low_memory_mb: 1024,
            // Super+Space switches input sources on GNOME/KDE; Cmd+Space is Spotlight; Win+Space
            // switches keyboard layouts.
            // One key that is easy to hold. A plain F-key is not taken by GNOME, KDE, Windows or macOS
            // (Fn on some laptops); Super+Space and Alt+Space switch input sources or open window menus.
            shortcut: "F9".into(),
            shortcut_mode: "hold".into(),
            replacements: Vec::new(),
            history_days: 30,
            migrations: Vec::new(),
            tier: "auto".into(),
            onboarded: false,
            language: "auto".into(),
            speech_pack: String::new(),
            cloud_provider: String::new(),
            cloud_model: String::new(),
            cloud_models: Default::default(),
            cloud_mode: "off".into(),
            cloud_region: String::new(),
            cloud_custom_url: String::new(),
            cloud_consented: String::new(),
            cloud_consents: Vec::new(),
            cloud_live: Vec::new(),
            models_dir: None,
            worker_path: None,
            input_device: String::new(),
            pause_media: false,
            pill_theme: "ember".into(),
            pill_accent: crate::pill::theme::DEFAULT_ACCENT.into(),
            check_updates: false,
        }
    }
}

impl Config {
    /// One-time upgrades of a saved file, each recorded by id so it never runs twice and never
    /// overrides a choice the user made afterwards. Returns whether anything changed.
    fn migrate(&mut self) -> bool {
        let mut changed = false;
        if !self.migrations.iter().any(|m| m == "shortcut-f9") {
            // the old default was awkward to hold: move people who never changed it
            if self.shortcut == "Super+Alt+Space" || self.shortcut == "Ctrl+Alt+Space" {
                self.shortcut = "F9".into();
            }
            self.migrations.push("shortcut-f9".into());
            changed = true;
        }
        if !self.migrations.iter().any(|m| m == "onboarded") {
            // an install that already dictates has been through setup in everything but name
            if voicio_models::can_dictate(&self.models_dir(), self.tier()) {
                self.onboarded = true;
            }
            self.migrations.push("onboarded".into());
            changed = true;
        }
        if !self.migrations.iter().any(|m| m == "cloud-mode") {
            // before cloud_mode existed, a chosen and consented provider meant "use it for every dictation"
            if !self.cloud_provider.is_empty() && self.cloud_consented == self.cloud_provider {
                self.cloud_mode = "always".into();
            }
            self.migrations.push("cloud-mode".into());
            changed = true;
        }
        if !self.migrations.iter().any(|m| m == "cloud-models") {
            // one model for the chosen provider became one model per provider
            if !self.cloud_provider.is_empty() && !self.cloud_model.is_empty() {
                self.cloud_models.entry(self.cloud_provider.clone()).or_insert_with(|| self.cloud_model.clone());
            }
            self.migrations.push("cloud-models".into());
            changed = true;
        }
        if !self.migrations.iter().any(|m| m == "smart-layout") {
            // "prose" used to be the default and means "never lay out lists or emails"; "auto" does it when you dictate one
            if self.cleanup_structure == "prose" {
                self.cleanup_structure = "auto".into();
            }
            self.migrations.push("smart-layout".into());
            changed = true;
        }
        if !self.migrations.iter().any(|m| m == "quiet-audio") {
            // Voicio must not touch other audio (pausing music) unless asked: it is off until switched on in Settings.
            self.pause_media = false;
            // The speech engine stays loaded between dictations, so the next one starts at once.
            if self.idle_unload_minutes <= 5.0 {
                self.idle_unload_minutes = 30.0;
            }
            self.migrations.push("quiet-audio".into());
            changed = true;
        }
        changed
    }

    /// The user agreed that recordings go to provider `id`.
    pub fn has_consent(&self, id: &str) -> bool {
        !id.is_empty() && (self.cloud_consented == id || self.cloud_consents.iter().any(|c| c == id))
    }

    pub fn grant_consent(&mut self, id: &str) {
        if !self.cloud_consents.iter().any(|c| c == id) {
            self.cloud_consents.push(id.to_string());
        }
    }

    pub fn revoke_consent(&mut self, id: &str) {
        self.cloud_consents.retain(|c| c != id);
        if self.cloud_consented == id {
            self.cloud_consented.clear();
        }
    }

    /// The pill theme in use; an unknown or hand-edited value means Ember.
    pub fn pill_theme_id(&self) -> &'static str {
        crate::pill::theme::normalize(&self.pill_theme)
    }

    /// The chosen cleanup model; an unknown or hand-edited id means S1-mini.
    pub fn cleanup_model_id(&self) -> &str {
        voicio_models::cleanup_models().find(|m| m.id == self.cleanup_model).map_or("s1-mini", |m| m.id)
    }

    /// The chosen cleanup model's catalog entry.
    pub fn cleanup_model_entry(&self) -> &'static voicio_models::Model {
        voicio_models::model(self.cleanup_model_id()).expect("s1-mini is in the catalog")
    }

    /// The model chosen for provider `id` ("" = its default).
    pub fn cloud_model_for(&self, id: &str) -> &str {
        self.cloud_models.get(id).map_or("", String::as_str)
    }

    /// The cloud provider in use: switched on, chosen AND consented to. None = fully local (the default).
    pub fn cloud_active(&self) -> Option<&str> {
        let on = matches!(self.cloud_mode.as_str(), "always" | "fallback");
        (on && !self.cloud_provider.is_empty() && self.cloud_consented == self.cloud_provider).then_some(self.cloud_provider.as_str())
    }

    /// The active provider streams live: its Live toggle is on and it has a live API.
    pub fn cloud_live_on(&self) -> bool {
        self.cloud_active().is_some_and(|id| self.cloud_live.iter().any(|l| l == id) && crate::cloud::provider(id).is_some_and(|p| p.live_supported()))
    }

    pub fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("io.github", "voicio", "voicio").map(|d| d.config_dir().join("config.toml"))
    }

    /// A missing file means defaults; a broken one is reported and ignored rather than fatal.
    pub fn load() -> Config {
        let Some(path) = Self::path() else { return Config::default() };
        migrate_from_whispr(&path);
        Self::load_from(&path)
    }

    fn load_from(path: &std::path::Path) -> Config {
        match std::fs::read_to_string(path) {
            Ok(text) => {
                let mut config = match parse_lenient(&text) {
                    Ok((c, dropped)) => {
                        if !dropped.is_empty() {
                            // keep the original: only the unreadable settings fall back to their defaults
                            let kept = crate::durable::set_aside(path).and_then(|k| crate::durable::write(path, text.as_bytes()).ok().map(|()| k));
                            eprintln!("voicio: ignoring invalid setting(s) {dropped:?} in {}{}", path.display(), kept.map(|k| format!("; a copy of the old file is {}", k.display())).unwrap_or_default());
                        }
                        c
                    }
                    Err(e) => {
                        // Keep the unreadable file aside: the next save must not destroy what the user wrote.
                        let kept = crate::durable::set_aside(path);
                        eprintln!("voicio: invalid {} ({e}); using defaults{}", path.display(), kept.map(|k| format!(", the old file is kept as {}", k.display())).unwrap_or_default());
                        Config::default()
                    }
                };
                if config.migrate() {
                    if let Err(e) = config.save_to(path) {
                        eprintln!("voicio: could not save the upgraded settings: {e}");
                    }
                }
                config
            }
            Err(_) => Config::default(),
        }
    }

    /// Atomic write: a crash mid-save never leaves a half-written config.
    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path().ok_or_else(|| std::io::Error::other("no config directory"))?;
        self.save_to(&path)
    }

    fn save_to(&self, path: &std::path::Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::durable::write(path, text.as_bytes())
    }

    /// Load, change, save, as one step under a process-wide lock, so two handlers never overwrite each
    /// other's change. Use this instead of `load(); mutate; save()`. Do not call it from inside `f`.
    /// ponytail: in-process only; another process (CLI) can still race, add a file lock if that matters.
    pub fn update(f: impl FnOnce(&mut Config)) -> std::io::Result<Config> {
        let path = Self::path().ok_or_else(|| std::io::Error::other("no config directory"))?;
        Self::update_at(&path, f)
    }

    fn update_at(path: &std::path::Path, f: impl FnOnce(&mut Config)) -> std::io::Result<Config> {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        // A read error (not a missing file) must not turn into "save defaults": that would wipe every setting.
        if let Err(e) = std::fs::metadata(path).and_then(|_| std::fs::read(path)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                return Err(e);
            }
        }
        let mut config = Self::load_from(path);
        f(&mut config);
        config.save_to(path)?;
        Ok(config)
    }

    /// The tier to run: the chosen one, or the recommendation for this computer.
    pub fn tier(&self) -> voicio_models::Tier {
        voicio_models::Tier::parse(&self.tier).unwrap_or_else(crate::models_cmd::recommended)
    }

    /// The installed language pack chosen as the speech model (None: the tier's own English model).
    pub fn chosen_speech(&self) -> Option<&'static voicio_models::Model> {
        let id = match (self.speech_pack.as_str(), self.language.as_str()) {
            ("", "hi") => "indic-hi",
            ("", _) => return None,
            (id, _) => id,
        };
        voicio_models::model(id).filter(|m| m.optional && m.engine_ready && voicio_models::status(&self.models_dir(), m) == voicio_models::Status::Installed)
    }

    /// Languages of the speech model in use ("English" unless an optional pack replaces it).
    pub fn speech_languages(&self) -> String {
        self.chosen_speech().map_or("English".into(), |m| m.languages.to_string())
    }

    /// True when the speech model in use is English only (clean-up is tuned for English).
    pub fn speech_is_english(&self) -> bool {
        self.chosen_speech().is_none_or(|m| m.languages.split(',').all(|l| l.trim().eq_ignore_ascii_case("english") || l.trim() == "en"))
    }

    /// Why English clean-up is off, when it is because of the speech model chosen.
    pub fn speech_lang_note(&self) -> Option<String> {
        (!self.speech_is_english()).then(|| format!("{} model in use: English clean-up is off", self.speech_languages()))
    }

    pub fn models_dir(&self) -> PathBuf {
        std::env::var_os("VOICIO_MODELS").map(PathBuf::from).or_else(|| self.models_dir.clone()).unwrap_or_else(|| {
            directories::BaseDirs::new()
                .map(|d| default_models_dir(&d.home_dir().join(".cache")))
                .unwrap_or_else(|| PathBuf::from("voicio-models"))
        })
    }
}

/// Parses the file, dropping only the top-level settings that do not fit (wrong type, bad value) so one
/// typo never resets `onboarded` or the cloud settings. Err only when the text is not TOML at all.
fn parse_lenient(text: &str) -> Result<(Config, Vec<String>), toml::de::Error> {
    if let Ok(c) = toml::from_str::<Config>(text) {
        return Ok((c, Vec::new()));
    }
    let table: toml::Table = toml::from_str(text)?;
    let (mut keep, mut dropped) = (toml::Table::new(), Vec::new());
    for (k, v) in table {
        let mut one = toml::Table::new();
        one.insert(k.clone(), v.clone());
        if one.try_into::<Config>().is_ok() {
            keep.insert(k, v);
        } else {
            dropped.push(k);
        }
    }
    keep.try_into::<Config>().map(|c| (c, dropped)).or_else(|_| Ok((Config::default(), vec!["*".into()])))
}

/// `<cache>/voicio`, moving the pre-rename `<cache>/whispr-voice-lab` there once. If the move fails
/// (another filesystem, permissions) the old folder keeps being used so nothing is downloaded twice.
fn default_models_dir(cache: &std::path::Path) -> PathBuf {
    let new = cache.join("voicio");
    let old = cache.join("whispr-voice-lab");
    if new.exists() || !old.is_dir() || std::fs::rename(&old, &new).is_ok() {
        new
    } else {
        old
    }
}

/// The app was called Whispr before it became Voicio: carry the settings over once.
fn migrate_from_whispr(new_path: &std::path::Path) {
    if new_path.exists() {
        return;
    }
    let old = directories::ProjectDirs::from("io.github", "whispr", "whispr").map(|d| d.config_dir().join("config.toml"));
    if let (Some(old), Some(dir)) = (old, new_path.parent()) {
        if old.is_file() && std::fs::create_dir_all(dir).is_ok() {
            let _ = std::fs::copy(old, new_path);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn unknown_settings_survive_a_save() {
        let config: Config = toml::from_str("cleanup = false\nfuture_setting = \"x\"").unwrap();
        let again: Config = toml::from_str(&toml::to_string(&config).unwrap()).unwrap();
        assert!(!again.cleanup);
        assert_eq!(again.unknown.get("future_setting").and_then(|v| v.as_str()), Some("x"));
    }

    #[test]
    fn the_old_models_folder_moves_once_and_a_new_one_is_never_overwritten() {
        let cache = std::env::temp_dir().join(format!("voicio-models-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&cache);
        std::fs::create_dir_all(cache.join("whispr-voice-lab")).unwrap();
        std::fs::write(cache.join("whispr-voice-lab/m.onnx"), b"x").unwrap();
        assert_eq!(super::default_models_dir(&cache), cache.join("voicio"));
        assert!(cache.join("voicio/m.onnx").is_file() && !cache.join("whispr-voice-lab").exists());
        std::fs::create_dir_all(cache.join("whispr-voice-lab")).unwrap(); // both exist: keep the new one untouched
        assert_eq!(super::default_models_dir(&cache), cache.join("voicio"));
        assert!(cache.join("whispr-voice-lab").is_dir() && cache.join("voicio/m.onnx").is_file());
        let fresh = cache.join("fresh"); // neither exists: the new path, nothing created
        assert_eq!(super::default_models_dir(&fresh), fresh.join("voicio"));
        std::fs::remove_dir_all(&cache).unwrap();
    }

    #[test]
    fn the_old_default_shortcut_moves_to_f9_once_and_a_custom_one_is_kept() {
        let mut old = super::Config { shortcut: "Super+Alt+Space".into(), migrations: vec![], ..Default::default() };
        assert!(old.migrate());
        assert_eq!(old.shortcut, "F9");
        assert!(!old.migrate(), "it runs once");
        old.shortcut = "Super+Alt+Space".into(); // a deliberate later choice is not overridden
        assert!(!old.migrate());
        assert_eq!(old.shortcut, "Super+Alt+Space");
        let mut custom = super::Config { shortcut: "Ctrl+Shift+D".into(), migrations: vec![], ..Default::default() };
        custom.migrate();
        assert_eq!(custom.shortcut, "Ctrl+Shift+D");
    }

    use super::*;

    #[test]
    fn cleanup_instructions_round_trip_and_default_empty() {
        assert_eq!(Config::default().cleanup_instructions, "");
        let c: Config = toml::from_str("cleanup_instructions = \"Use British spelling.\\nSign emails as Sam.\"").unwrap();
        let again: Config = toml::from_str(&toml::to_string(&c).unwrap()).unwrap();
        assert_eq!(again.cleanup_instructions, "Use British spelling.\nSign emails as Sam.");
        let (bad, dropped) = parse_lenient("cleanup_instructions = 5\nonboarded = true").unwrap();
        assert!(bad.onboarded && bad.cleanup_instructions.is_empty());
        assert_eq!(dropped, ["cleanup_instructions"]);
    }

    #[test]
    fn one_bad_setting_is_dropped_and_the_rest_is_kept() {
        let (c, dropped) = parse_lenient("onboarded = true\ncloud_provider = \"groq\"\nlive_text = \"yes\"\nidle_unload_minutes = [1]").unwrap();
        assert!(c.onboarded && c.cloud_provider == "groq" && c.live_text, "the default for live_text");
        assert_eq!(dropped, ["idle_unload_minutes", "live_text"]);
        assert!(parse_lenient("not = [valid").is_err());
    }

    #[test]
    fn concurrent_updates_lose_nothing_and_the_dir_is_private() {
        let dir = std::env::temp_dir().join(format!("voicio-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("sub/config.toml");
        let threads: Vec<_> = (0..8).map(|i| { let p = path.clone(); std::thread::spawn(move || Config::update_at(&p, |c| c.cloud_live.push(format!("p{i}"))).unwrap()) }).collect();
        threads.into_iter().for_each(|t| { t.join().unwrap(); });
        assert_eq!(Config::load_from(&path).cloud_live.len(), 8);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(path.parent().unwrap()).unwrap().permissions().mode() & 0o777, 0o700);
        }
    }

    #[test]
    fn consent_is_per_provider_and_revocable() {
        let mut c = Config::default();
        assert!(!c.has_consent("groq") && !c.has_consent(""));
        c.grant_consent("groq");
        c.grant_consent("groq");
        assert!(c.has_consent("groq") && !c.has_consent("openai") && c.cloud_consents.len() == 1);
        c.cloud_consented = "groq".into();
        c.revoke_consent("groq");
        assert!(!c.has_consent("groq") && c.cloud_consented.is_empty());
    }

    #[test]
    fn the_single_cloud_model_moves_to_the_per_provider_map_once() {
        let mut c = super::Config { cloud_provider: "groq".into(), cloud_model: "whisper-large-v3".into(), migrations: vec![], ..Default::default() };
        c.migrate();
        assert_eq!(c.cloud_model_for("groq"), "whisper-large-v3");
        assert_eq!(c.cloud_model_for("openai"), "");
    }

    #[test]
    fn cloud_is_off_unless_chosen_and_consented() {
        let mut c = Config::default();
        assert_eq!(c.cloud_active(), None);
        c.cloud_mode = "always".into();
        c.cloud_provider = "groq".into();
        assert_eq!(c.cloud_active(), None, "chosen but not consented");
        c.cloud_consented = "deepgram".into();
        assert_eq!(c.cloud_active(), None, "consent is per provider");
        c.cloud_consented = "groq".into();
        assert_eq!(c.cloud_active(), Some("groq"));
        c.cloud_mode = "off".into();
        assert_eq!(c.cloud_active(), None, "mode off wins");
    }

    #[test]
    fn an_old_enabled_cloud_provider_becomes_mode_always_once() {
        let mut old: Config = toml::from_str("cloud_provider = \"groq\"\ncloud_consented = \"groq\"\nmigrations = [\"shortcut-f9\", \"onboarded\"]").unwrap();
        assert_eq!(old.cloud_mode, "off");
        assert!(old.migrate());
        assert_eq!((old.cloud_mode.as_str(), old.cloud_active()), ("always", Some("groq")));
        old.cloud_mode = "off".into();
        assert!(!old.migrate(), "a later choice is kept");
        let mut unconsented: Config = toml::from_str("cloud_provider = \"groq\"\nmigrations = [\"shortcut-f9\", \"onboarded\"]").unwrap();
        unconsented.migrate();
        assert_eq!(unconsented.cloud_mode, "off");
    }

    #[test]
    fn the_pill_theme_is_optional_validated_and_round_trips() {
        let old: Config = toml::from_str("cleanup = false").unwrap();
        assert_eq!((old.pill_theme_id(), old.pill_accent.as_str()), ("ember", "#FF7A45"));
        let c: Config = toml::from_str("pill_theme = \"Sakura\"\npill_accent = \"#12ab34\"").unwrap();
        let again: Config = toml::from_str(&toml::to_string(&c).unwrap()).unwrap();
        assert_eq!((again.pill_theme_id(), again.pill_accent.as_str()), ("sakura", "#12ab34"));
        let bad: Config = toml::from_str("pill_theme = \"neon\"\npill_accent = \"blue\"").unwrap();
        assert_eq!(bad.pill_theme_id(), "ember");
        assert_eq!(crate::pill::theme::accent_or_default(&bad.pill_accent), crate::pill::theme::accent_or_default(""));
    }

    #[test]
    fn partial_config_keeps_defaults_for_missing_keys() {
        let config: Config = toml::from_str("idle_unload_minutes = 1.5\ncleanup = false").unwrap();
        assert_eq!(config.idle_unload_minutes, 1.5);
        assert!(!config.cleanup);
        assert_eq!(config.low_memory_mb, Config::default().low_memory_mb);
    }
}
