//! D-Bus service for Linux front-ends (the GNOME Shell extension).
//!
//! `io.github.voicio.Engine` at `/io/github/voicio/Engine`:
//! methods `Start() Stop() Toggle() Cancel() OpenSettings() Attach() Detach()`,
//! panel menu: `Recent(n) -> as` (previews), `CopyRecent(i)`, `MenuInfo() -> (history_on, paused, update_line, notes_url, version)`,
//! `SetPaused(b)`, `CheckUpdates()`, `Quit()`, `OpenPage("home|history|settings")`, `OpenReleaseNotes()`, `Status() -> (state, rss_mb, peak_mb, model)`;
//! signals `Preview(text)` (everything said so far), `Done(text)` (final, cleaned),
//! `StateChanged(state)` (idle | listening | finishing), `Level(0..1)` (mic loudness, ~20/s), `Error(message)`.
//! Pill theme: `GetTheme() -> json` (palette, see `pill::theme::json`), signals `ThemeChanged(json)` and `ThemePreview()`.

use crate::agent::{Cmd, Msg};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zbus::blocking::object_server::InterfaceRef;
use zbus::object_server::SignalEmitter;
use zbus::{block_on, interface};

/// Tests set VOICIO_INSTANCE so they never claim the real agent's name.
fn bus_name() -> String {
    match std::env::var("VOICIO_INSTANCE") {
        Ok(suffix) if !suffix.is_empty() => format!("io.github.voicio.Engine.{}", suffix.replace(|c: char| !c.is_ascii_alphanumeric(), "_")),
        _ => "io.github.voicio.Engine".into(),
    }
}
const OBJECT_PATH: &str = "/io/github/voicio/Engine";

/// The bus name of the connected GNOME extension (the shell), if one has attached.
type Attached = Arc<Mutex<Option<Ext>>>;

/// What the connected extension does for itself: older ones draw their own pill and own the
/// shortcut; newer ones leave both to the agent (they type, and ask if the shortcut is bound).
#[derive(Clone, Debug)]
pub struct Ext {
    name: Option<String>,
    pub draws_pill: bool,
    pub owns_shortcut: bool,
    /// Sends `PillShown` once its capsule is really on screen (Attach3). Older ones never do, so a
    /// missing ack means nothing for them.
    pub acks: bool,
}

/// When the extension last said its capsule is visible.
type Ack = Arc<Mutex<Option<Instant>>>;

struct Service {
    tx: Mutex<Sender<Msg>>,
    attached: Attached,
    ack: Ack,
}

impl Service {
    fn command(&self, cmd: Cmd) {
        let _ = self.tx.lock().unwrap_or_else(|e| e.into_inner()).send(Msg::Command(cmd));
    }

    fn is_extension(&self, header: &zbus::message::Header<'_>) -> bool {
        let sender = header.sender().map(|s| s.to_string());
        sender.is_some() && self.attached.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|e| e.name == sender)
    }

    fn attach_as(&self, header: zbus::message::Header<'_>, acks: bool) -> bool {
        let name = header.sender().map(|s| s.to_string());
        *self.attached.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ext { name, draws_pill: false, owns_shortcut: false, acks });
        crate::desktop::wants_xwayland()
    }
}

#[interface(name = "io.github.voicio.Engine")]
impl Service {
    fn start(&self) {
        self.command(Cmd::Start);
    }

    fn stop(&self) {
        self.command(Cmd::Stop);
    }

    fn toggle(&self) {
        self.command(Cmd::Toggle);
    }

    fn cancel(&self) {
        self.command(Cmd::Cancel);
    }

    /// The GNOME extension announces itself, so the agent knows someone is there to type the text.
    fn attach(&self, #[zbus(header)] header: zbus::message::Header<'_>) {
        let name = header.sender().map(|s| s.to_string());
        *self.attached.lock().unwrap_or_else(|e| e.into_inner()) = Some(Ext { name, draws_pill: true, owns_shortcut: true, acks: false });
    }

    /// Newer extensions: they only type. Returns whether the agent draws the pill itself (so the
    /// extension should not draw one too).
    fn attach2(&self, #[zbus(header)] header: zbus::message::Header<'_>) -> bool {
        self.attach_as(header, false)
    }

    /// Like `attach2`, and the extension will call `PillShown(visible)` once its capsule is on screen,
    /// so the agent can show a pill or a notification of its own when it never arrives.
    fn attach3(&self, #[zbus(header)] header: zbus::message::Header<'_>) -> bool {
        self.attach_as(header, true)
    }

    /// The extension's capsule is (true) or is not (false) visible right now.
    fn pill_shown(&self, #[zbus(header)] header: zbus::message::Header<'_>, visible: bool) {
        let sender = header.sender().map(|s| s.to_string());
        let ours = self.attached.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|e| e.name == sender);
        if visible && ours {
            *self.ack.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        }
    }

    /// Whether the desktop's shortcut service has accepted Voicio's shortcut. If not, a newer
    /// extension binds the key itself as a fallback.
    fn shortcut_bound(&self) -> bool {
        crate::hotkey::portal_bound()
    }

    /// The key the user chose, in GNOME's accelerator form ("<Alt><Super>space"): what the extension's fallback binding must grab.
    fn shortcut(&self) -> String {
        crate::gnome_keys::accel(&crate::hotkey::wanted_shortcut())
    }

    /// The extension reports that it bound (true) or released (false) the key itself.
    fn fallback_bound(&self, on: bool) {
        crate::hotkey::set_extension_bound(on);
        let _ = self.tx.lock().unwrap_or_else(|e| e.into_inner()).send(crate::agent::Msg::Command(crate::agent::Cmd::Recheck));
    }

    /// The extension could not type `text` into the focused app (no input-method focus, keys it cannot
    /// press): type it with the agent's own path, and fall back to the clipboard.
    fn typing_failed(&self, text: &str) {
        // Only the attached extension may ask the agent to type: any other session-bus client could inject keystrokes.
        if self.attached.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            return;
        }
        eprintln!("voicio: the extension could not type {} chars; typing them from the agent", text.chars().count());
        let text = text.to_string();
        crate::typing::type_async(text.clone(), move |result| {
            if let Err(e) = result {
                eprintln!("voicio: could not type either ({e}); the text is on the clipboard");
                crate::ui::deliver(text, false);
            }
        });
    }

    fn detach(&self) {
        *self.attached.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    fn open_settings(&self) {
        self.command(Cmd::OpenSettings);
    }

    /// The panel indicator's "Open ... / History / Settings": `home`, `history` or `settings`.
    fn open_page(&self, page: &str) {
        match page {
            "history" => self.command(Cmd::OpenPage(crate::ui::Page::History)),
            "settings" => self.command(Cmd::OpenPage(crate::ui::Page::Settings)),
            "meetings" => self.command(Cmd::OpenPage(crate::ui::Page::Meetings)),
            _ => self.command(Cmd::OpenSettings),
        }
    }

    /// One-line previews of the last `n` (at most 8) dictations, newest first; empty when history is
    /// off. Only the attached extension may read them: they are the user's text.
    fn recent(&self, #[zbus(header)] header: zbus::message::Header<'_>, n: u32) -> Vec<String> {
        if !self.is_extension(&header) {
            return Vec::new();
        }
        crate::tray_menu::recents().iter().take((n as usize).min(crate::tray_menu::RECENT_MAX)).map(|t| crate::tray_menu::preview(t, 60)).collect()
    }

    /// Copies recent dictation `index` (0 = the last) with the agent's clipboard helper.
    fn copy_recent(&self, #[zbus(header)] header: zbus::message::Header<'_>, index: u32) {
        if self.is_extension(&header) {
            self.command(Cmd::CopyRecent(index as usize));
        }
    }

    /// (history kept, paused, update line, release-notes URL or "", version): the rest of the indicator's menu.
    fn menu_info(&self) -> (bool, bool, String, String, String) {
        let update = crate::update::state();
        let url = match &update {
            crate::update::UpdateState::Available { url, .. } => url.clone(),
            _ => String::new(),
        };
        (crate::config::Config::load().history_days > 0, crate::tray_menu::paused(), crate::tray_menu::update_line(&update), url, crate::update::CURRENT.into())
    }

    /// The indicator's "Quit Voicio" (only the attached extension may).
    fn quit(&self, #[zbus(header)] header: zbus::message::Header<'_>) {
        if self.is_extension(&header) {
            self.command(Cmd::Quit);
        }
    }

    /// The indicator's "Start/Stop meeting notes".
    fn toggle_meeting(&self) {
        self.command(Cmd::Meeting);
    }

    /// True from the start of meeting notes until they are saved.
    fn meeting_active(&self) -> bool {
        crate::tray_menu::meeting()
    }

    fn set_paused(&self, on: bool) {
        self.command(Cmd::Pause(on));
    }

    /// "Check for updates now": the only way a check starts without the opt-in setting.
    fn check_updates(&self) {
        self.command(Cmd::CheckUpdates);
    }

    /// Opens a release page (the user clicked "Release notes"); only our own releases.
    fn open_release_notes(&self) {
        if let crate::update::UpdateState::Available { url, .. } = crate::update::state() {
            crate::ui::open_url(&url);
        }
    }

    fn status(&self) -> (String, f64, f64, String) {
        let (reply_tx, reply_rx) = mpsc::channel();
        self.command(Cmd::Status(reply_tx));
        match reply_rx.recv_timeout(Duration::from_secs(2)) {
            Ok(s) => (s.state.to_string(), s.rss_mb.round(), s.peak_mb.round(), s.model),
            Err(_) => ("idle".into(), 0.0, 0.0, "agent busy".into()),
        }
    }

    /// The pill's palette as JSON (`pill::theme::json`); older extensions never ask and keep Ember.
    fn get_theme(&self) -> String {
        let config = crate::config::Config::load();
        crate::pill::theme::json(&config.pill_theme, &config.pill_accent)
    }

    #[zbus(signal)]
    async fn shortcut_changed(emitter: &SignalEmitter<'_>, accel: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn theme_changed(emitter: &SignalEmitter<'_>, theme: &str) -> zbus::Result<()>;

    /// Settings' Preview button: play listening, tidying, typed on the extension's pill (it types nothing).
    #[zbus(signal)]
    async fn theme_preview(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn preview(emitter: &SignalEmitter<'_>, text: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn done(emitter: &SignalEmitter<'_>, text: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn state_changed(emitter: &SignalEmitter<'_>, state: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn level(emitter: &SignalEmitter<'_>, level: f64) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn error(emitter: &SignalEmitter<'_>, message: &str) -> zbus::Result<()>;
}

pub struct Bus {
    _connection: zbus::blocking::Connection,
    iface: InterfaceRef<Service>,
    attached: Attached,
    ack: Ack,
}

impl Bus {
    pub fn connect(tx: Sender<Msg>) -> Result<Bus, String> {
        let attached: Attached = Arc::new(Mutex::new(None));
        let ack: Ack = Arc::new(Mutex::new(None));
        let service = Service { tx: Mutex::new(tx), attached: attached.clone(), ack: ack.clone() };
        let connection = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.name(bus_name()))
            .and_then(|b| b.serve_at(OBJECT_PATH, service))
            .and_then(|b| b.build())
            .map_err(|e| format!("D-Bus: {e} (is another Voicio already running?)"))?;
        let iface = connection.object_server().interface::<_, Service>(OBJECT_PATH).map_err(|e| e.to_string())?;
        watch_extension(&connection, attached.clone());
        Ok(Bus { _connection: connection, iface, attached, ack })
    }

    pub fn extension_attached(&self) -> bool {
        self.attached.lock().unwrap_or_else(|e| e.into_inner()).is_some()
    }

    pub fn ack_handle(&self) -> Arc<Mutex<Option<Instant>>> {
        self.ack.clone()
    }

    pub fn extension(&self) -> Option<Ext> {
        self.attached.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn theme_changed(&self, json: &str) {
        let _ = block_on(Service::theme_changed(self.iface.signal_emitter(), json));
    }

    /// The user picked another key: the extension's fallback binding follows.
    pub fn shortcut_changed(&self, accel: &str) {
        let _ = block_on(Service::shortcut_changed(self.iface.signal_emitter(), accel));
    }

    pub fn theme_preview(&self) {
        let _ = block_on(Service::theme_preview(self.iface.signal_emitter()));
    }

    pub fn preview(&self, text: &str) {
        let _ = block_on(Service::preview(self.iface.signal_emitter(), text));
    }

    pub fn done(&self, text: &str) {
        let _ = block_on(Service::done(self.iface.signal_emitter(), text));
    }

    pub fn state(&self, state: &str) {
        let _ = block_on(Service::state_changed(self.iface.signal_emitter(), state));
    }

    pub fn level(&self, level: f64) {
        let _ = block_on(Service::level(self.iface.signal_emitter(), level));
    }

    pub fn error(&self, message: &str) {
        let _ = block_on(Service::error(self.iface.signal_emitter(), message));
    }
}

/// The extension never says goodbye when the shell crashes or restarts. Watch its bus name, so a
/// vanished extension hands the pill and the clipboard fallback back to the agent.
fn watch_extension(connection: &zbus::blocking::Connection, attached: Attached) {
    let Ok(proxy) = zbus::blocking::fdo::DBusProxy::new(connection) else { return };
    let Ok(signals) = proxy.receive_name_owner_changed() else { return };
    let _ = std::thread::Builder::new().name("dbus-watch".into()).spawn(move || {
        for signal in signals {
            let Ok(args) = signal.args() else { continue };
            if args.new_owner().is_none() {
                let mut attached = attached.lock().unwrap_or_else(|e| e.into_inner());
                if attached.as_ref().and_then(|e| e.name.as_deref()) == Some(args.name().as_str()) {
                    eprintln!("voicio: the GNOME extension left the bus; drawing the pill and keeping text on the clipboard");
                    *attached = None;
                }
            }
        }
    });
}

/// Desktop notification (org.freedesktop.Notifications), used when text went to the clipboard.
pub fn notify(summary: &str, body: &str) {
    notify_replace(0, summary, body, 4000);
}

/// Shows (or, with the id a previous call returned, updates in place) a notification; returns its
/// id, or 0 when the desktop has no notification service. `timeout_ms` 0 keeps it until closed.
pub fn notify_replace(replaces: u32, summary: &str, body: &str, timeout_ms: i32) -> u32 {
    let result = zbus::blocking::Connection::session().and_then(|connection| {
        let hints: std::collections::HashMap<&str, zbus::zvariant::Value> = std::collections::HashMap::new();
        connection.call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &("Voicio", replaces, "audio-input-microphone-symbolic", summary, body, Vec::<&str>::new(), hints, timeout_ms),
        )
    });
    match result.and_then(|m| m.body().deserialize::<u32>()) {
        Ok(id) => id,
        Err(e) => {
            eprintln!("voicio: {summary}: {body} (notification failed: {e})");
            0
        }
    }
}

/// Removes a notification shown by `notify_replace`.
pub fn close_notification(id: u32) {
    if id == 0 {
        return;
    }
    let _ = zbus::blocking::Connection::session().and_then(|c| {
        c.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "CloseNotification", &(id,))
    });
}

