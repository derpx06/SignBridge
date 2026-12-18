//! Routes dictation output to the right place for this desktop:
//! - GNOME: D-Bus to the extension (live preedit in the focused field, then commit).
//! - Windows / macOS / X11: floating overlay with the live text, then typed keystrokes.
//! - Other Wayland: tray state while listening, then the clipboard + a notification.
//!
//! The tray icon (where present) mirrors the state everywhere but GNOME.

use crate::agent::Msg;
use crate::config::Config;
use crate::desktop::Desktop;
use crate::ui;
use crate::desktop::{ExtPill, PillBackend};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

/// How long the extension has, after a dictation starts, to say its capsule is on screen.
#[cfg(target_os = "linux")]
const ACK_MS: u64 = 600;

/// The pill's safety net, shared with the watchdog thread of the current dictation.
#[derive(Default)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
struct Net {
    /// Bumped at every state change that ends or starts a dictation; a stale watchdog sees it and gives up.
    epoch: AtomicU64,
    /// Our own overlay stands in for a capsule that did not show.
    overlay: AtomicBool,
    /// The stand-in notification, 0 when none.
    note: AtomicU32,
    /// The extension missed its acknowledgement last time (cleared when one arrives).
    missed: AtomicBool,
    /// The backend last logged, so the log has one line per change, not per dictation.
    logged: Mutex<Option<PillBackend>>,
}

impl Net {
    /// Takes the stand-ins down (the caller hides the overlay while `overlay` is still set).
    fn clear(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        self.overlay.store(false, Ordering::SeqCst);
        #[cfg(target_os = "linux")]
        crate::dbus::close_notification(self.note.swap(0, Ordering::SeqCst));
    }
}

pub struct Frontend {
    desktop: Desktop,
    net: Arc<Net>,
    #[cfg(target_os = "linux")]
    bus: Option<crate::dbus::Bus>,
}

impl Frontend {
    pub fn new(desktop: Desktop, tx: Sender<Msg>) -> Result<Frontend, String> {
        #[cfg(target_os = "linux")]
        {
            // The D-Bus API is the GNOME extension's channel; elsewhere it is a bonus, not a must.
            let bus = match crate::dbus::Bus::connect(tx) {
                Ok(bus) => Some(bus),
                Err(e) if desktop == Desktop::Gnome => return Err(e),
                Err(e) => {
                    eprintln!("voicio: {e}");
                    None
                }
            };
            Ok(Frontend { desktop, net: Arc::default(), bus })
        }
        #[cfg(not(target_os = "linux"))]
        {
            let _ = tx;
            Ok(Frontend { desktop, net: Arc::default() })
        }
    }

    pub fn preview(&self, text: &str) {
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.preview(text);
        }
        if self.pill() {
            ui::overlay_text(text.to_string()); // words only: a late partial must not change the pill's state
        }
    }

    pub fn done(&self, text: &str, basic: bool) {
        if !text.is_empty() {
            ui::add_history(text.to_string(), basic);
        }
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.done(text);
        }
        if text.is_empty() {
            return;
        }
        ui::hide_overlay(); // first, so the pill is already leaving before the keystrokes land
        // Wayland without the extension cannot type through a toolkit: ask the desktop's
        // RemoteDesktop portal (first use shows its permission prompt), and never lose the text.
        #[cfg(target_os = "linux")]
        if self.portal_typing() {
            let text = text.to_string();
            let pill = self.pill();
            crate::typing::type_async(text.clone(), move |result| {
                if let Err(e) = result {
                    // the whole text goes to the clipboard, even if part of it was typed already
                    eprintln!("voicio: could not type ({e}); the full text is on the clipboard");
                    if pill {
                        ui::notice(crate::pill::model::NoticeKind::Warn, "Typing failed: full text copied, paste it".into());
                    }
                    ui::deliver(text, false);
                }
            });
            return;
        }
        if self.desktop != Desktop::Gnome {
            ui::deliver(text.to_string(), self.desktop.types_text());
        }
    }

    /// Wayland sessions where nothing but the portal can type: GNOME until its extension has
    /// attached (the extension types itself), and other Wayland compositors.
    #[cfg(target_os = "linux")]
    fn portal_typing(&self) -> bool {
        match self.desktop {
            Desktop::Gnome => !self.attached(),
            Desktop::Wayland => true,
            _ => false,
        }
    }

    /// The on-screen pill: always where the desktop has an overlay, and on GNOME until the extension
    /// (which draws its own pill) has loaded.
    fn pill(&self) -> bool {
        if self.net.overlay.load(Ordering::SeqCst) {
            return true; // the stand-in for an extension capsule that did not show
        }
        #[cfg(target_os = "linux")]
        if self.desktop == Desktop::Gnome {
            // The extension's pill only when it draws one; otherwise ours, wherever XWayland exists.
            return !self.extension_draws_pill() && crate::desktop::wants_xwayland();
        }
        self.desktop.has_overlay()
    }

    #[cfg(target_os = "linux")]
    fn attached(&self) -> bool {
        self.bus.as_ref().is_some_and(|b| b.extension_attached())
    }

    /// A connected extension that draws the pill itself (older ones do; newer ones leave it to us).
    #[cfg(target_os = "linux")]
    fn extension_draws_pill(&self) -> bool {
        self.bus.as_ref().and_then(|b| b.extension()).is_some_and(|e| e.draws_pill)
    }

    /// A connected extension that binds the shortcut itself (older ones do).
    pub fn extension_owns_shortcut(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.bus.as_ref().and_then(|b| b.extension()).is_some_and(|e| e.owns_shortcut)
        }
        #[cfg(not(target_os = "linux"))]
        false
    }

    /// The GNOME extension is loaded and owns the shortcut and the typing.
    pub fn extension_attached(&self) -> bool {
        #[cfg(target_os = "linux")]
        {
            self.desktop == Desktop::Gnome && self.attached()
        }
        #[cfg(not(target_os = "linux"))]
        false
    }

    /// What the extension's capsule is doing, for the backend decision.
    fn ext_pill(&self) -> ExtPill {
        #[cfg(target_os = "linux")]
        if self.desktop == Desktop::Gnome {
            if let Some(e) = self.bus.as_ref().and_then(|b| b.extension()) {
                if e.draws_pill || !crate::desktop::wants_xwayland() {
                    return if self.net.missed.load(Ordering::SeqCst) { ExtPill::Missing } else { ExtPill::Showing };
                }
            }
        }
        ExtPill::Absent
    }

    /// Where the pill is drawn right now (also what `health` reports).
    pub fn pill_backend(&self) -> PillBackend {
        crate::desktop::pick_pill_backend(&crate::desktop::pill_env(self.desktop, self.ext_pill()))
    }

    /// A dictation starts: log the backend once, and make sure something is on screen. A notification
    /// when no overlay exists at all; a watchdog when the extension should show the capsule.
    fn begin_pill(&self) {
        self.net.clear();
        let backend = crate::desktop::pick_pill_backend(&crate::desktop::pill_env(
            self.desktop,
            if self.ext_pill() == ExtPill::Absent { ExtPill::Absent } else { ExtPill::Showing },
        ));
        let mut logged = self.net.logged.lock().unwrap_or_else(|e| e.into_inner());
        if *logged != Some(backend) {
            eprintln!("voicio: pill backend: {}", backend.name());
            *logged = Some(backend);
        }
        drop(logged);
        #[cfg(target_os = "linux")]
        match backend {
            PillBackend::Notification => self.net.note.store(crate::dbus::notify_replace(0, "Voicio is listening", "", 30_000), Ordering::SeqCst),
            PillBackend::GnomeExtension => self.watch_capsule(),
            _ => {}
        }
    }

    /// Gives the extension `ACK_MS` to confirm its capsule is visible. Without that, draw our own pill
    /// (if the app runs on X11) or show a notification. Extensions that cannot confirm are trusted.
    #[cfg(target_os = "linux")]
    fn watch_capsule(&self) {
        let Some(bus) = &self.bus else { return };
        if !bus.extension().is_some_and(|e| e.acks) {
            return;
        }
        let (net, ack, desktop) = (self.net.clone(), bus.ack_handle(), self.desktop);
        let (started, epoch) = (std::time::Instant::now(), net.epoch.load(Ordering::SeqCst));
        let _ = std::thread::Builder::new().name("pill-watch".into()).spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(ACK_MS));
            if net.epoch.load(Ordering::SeqCst) != epoch {
                return; // the dictation ended (or a new one began)
            }
            if ack.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t >= started) {
                net.missed.store(false, Ordering::SeqCst);
                return;
            }
            net.missed.store(true, Ordering::SeqCst);
            let backend = crate::desktop::pick_pill_backend(&crate::desktop::pill_env(desktop, ExtPill::Missing));
            eprintln!("voicio: the GNOME extension did not show its capsule within {ACK_MS} ms; pill backend: {}", backend.name());
            match backend {
                PillBackend::XWayland | PillBackend::X11 => {
                    net.overlay.store(true, Ordering::SeqCst);
                    ui::overlay("listening", None);
                }
                PillBackend::Notification => net.note.store(crate::dbus::notify_replace(0, "Voicio is listening", "", 30_000), Ordering::SeqCst),
                _ => {}
            }
            if net.epoch.load(Ordering::SeqCst) != epoch {
                // the dictation ended while we were drawing: take it all down again
                if net.overlay.swap(false, Ordering::SeqCst) {
                    ui::hide_overlay();
                }
                crate::dbus::close_notification(net.note.swap(0, Ordering::SeqCst));
            }
        });
    }

    pub fn state(&self, state: &'static str) {
        if state == "listening" {
            self.begin_pill();
        }
        ui::set_state(state);
        #[cfg(target_os = "linux")]
        match state {
            "listening" if crate::config::Config::load().pause_media => crate::media::pause_playing(),
            "idle" => crate::media::resume_paused(),
            _ => {}
        }
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.state(state);
        }
        if self.pill() {
            match state {
                "listening" | "finishing" => ui::overlay(state, None),
                _ => ui::hide_overlay(),
            }
        }
        #[cfg(target_os = "linux")]
        {
            let note = self.net.note.load(Ordering::SeqCst);
            if note != 0 && state == "finishing" {
                crate::dbus::notify_replace(note, "Voicio is finishing", "", 30_000);
            }
        }
        if !matches!(state, "listening" | "finishing") {
            self.net.clear(); // after the hide above, which still saw our overlay
        }
    }

    /// Settings' Preview: our own pill when we draw it, else the GNOME extension's (it types nothing).
    pub fn preview_pill(&self) {
        if self.pill() {
            ui::preview_pill();
            return;
        }
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.theme_preview();
        }
    }

    /// The user chose another key: the GNOME extension's fallback binding follows (GNOME accelerator form).
    pub fn shortcut_changed(&self, shortcut: &str) {
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.shortcut_changed(&crate::gnome_keys::accel(shortcut));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = shortcut;
    }

    /// The pill's theme changed: the extension (if any) redraws with the new palette.
    pub fn theme_changed(&self, config: &Config) {
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.theme_changed(&crate::pill::theme::json(&config.pill_theme, &config.pill_accent));
        }
        #[cfg(not(target_os = "linux"))]
        let _ = config;
    }

    /// Mic loudness 0..1 for the pill's waveform.
    pub fn level(&self, level: f64) {
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.level(level);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = level;
    }

    /// Raw microphone RMS for the pill (it levels itself; the 0..1 `level` is for the bars).
    pub fn meter(&self, bands: crate::pill::model::Bands) {
        if self.pill() {
            ui::meter(bands);
        }
    }

    /// A message with its own look in the pill (and, on GNOME, the extension's pill via the error signal).
    pub fn notice(&self, kind: crate::pill::model::NoticeKind, text: &str) {
        if self.pill() {
            ui::notice(kind, text.to_string());
        }
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.error(text);
        }
    }

    /// The speech models are loading (the pill fills its lattice in) or ready.
    pub fn warming(&self, on: bool) {
        ui::set_loading(on);
        if self.pill() {
            ui::warming(on);
        }
    }

    /// One problem, told twice: `short` for the pill (a few words), `long` for the log and the
    /// GNOME extension (what happened and what to do).
    pub fn problem(&self, kind: crate::pill::model::NoticeKind, short: &str, long: &str) {
        eprintln!("voicio: {long}");
        if self.pill() {
            ui::notice(kind, short.to_string());
        }
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.error(long);
        }
    }

    pub fn error(&self, message: &str) {
        eprintln!("voicio: {message}");
        if self.pill() {
            ui::overlay_message(message.to_string());
        }
        #[cfg(target_os = "linux")]
        if let Some(bus) = &self.bus {
            bus.error(message);
        }
    }

    /// Checks what Voicio needs and shows the first problem (with its fix) on the Home page.
    pub fn health(&self, config: &Config) {
        use cpal::traits::HostTrait;
        let facts = crate::health::Facts {
            desktop: self.desktop,
            has_mic: cpal::default_host().default_input_device().is_some(),
            models_ready: voicio_models::can_dictate_with(&config.models_dir(), config.tier(), config.chosen_speech()),
            extension_attached: self.extension_attached(),
            #[cfg(target_os = "linux")]
            portal_typing_allowed: crate::typing::allowed(),
            #[cfg(not(target_os = "linux"))]
            portal_typing_allowed: true,
            pill: self.pill_backend(),
            shortcut_denied: crate::hotkey::portal_failed(),
            fallback: crate::hotkey::fallback(),
            shortcut_ready: crate::hotkey::shortcut_active() || self.extension_owns_shortcut() || !matches!(self.desktop, Desktop::Gnome | Desktop::Wayland),
        };
        let issues = crate::health::check(&facts);
        ui::set_health(issues.first().map(|i| (i.problem.clone(), i.fix.clone(), i.action.map(|a| a.label()).unwrap_or("").to_string())));
    }

    pub fn models(&self, line: &str) {
        ui::set_models(line.to_string());
    }

    /// The key and mode that work right now, or None while nothing is bound (yet).
    pub fn bound_shortcut(&self, config: &Config) -> Option<(String, String)> {
        match crate::hotkey::fallback() {
            // The GNOME keybinding fallback runs `voicio toggle`: no key release, so tap only.
            Some(crate::hotkey::Fallback::Active { key, .. }) => Some((key, "toggle".into())),
            _ if crate::hotkey::shortcut_active() || self.extension_owns_shortcut() || !matches!(self.desktop, Desktop::Gnome | Desktop::Wayland) => {
                Some((config.shortcut.clone(), config.shortcut_mode.clone()))
            }
            _ => None,
        }
    }

    fn shortcut_hint(&self, config: &Config) -> String {
        let how = match config.shortcut_mode.as_str() {
            "toggle" => "press to start, press again to stop",
            "hold-or-tap" => "hold while speaking, or tap to start and stop",
            _ => "hold while speaking, let go to type",
        };
        format!("Shortcut: {} ({how}). Any desktop shortcut can also run `voicio toggle`.", config.shortcut)
    }

    /// Opens the app window on the Models page (first run, or a model is missing).
    pub fn open_models(&self, config: &Config) {
        ui::open_window(config.clone(), self.shortcut_hint(config), ui::Page::Models);
    }

    /// Opens the first-run setup (welcome, microphone, shortcut, pack, download, options).
    pub fn open_onboarding(&self, config: &Config) {
        ui::open_window(config.clone(), self.shortcut_hint(config), ui::Page::Onboarding);
    }

    pub fn open_page(&self, config: &Config, page: ui::Page) {
        ui::open_window(config.clone(), self.shortcut_hint(config), page);
    }

    /// The tray's "copy this dictation": clipboard, then a "Copied" pill notice where we draw a pill
    /// (the GNOME extension's menu says it itself).
    pub fn copy_text(&self, text: String) {
        ui::copy_text(text);
        if self.pill() {
            ui::notice(crate::pill::model::NoticeKind::Info, "Copied".into());
        }
    }

    pub fn open_settings(&self, config: &Config) {
        ui::open_window(config.clone(), self.shortcut_hint(config), ui::Page::Home);
    }
}
