//! Slint UI on the main thread (required on macOS): tray icon + menu where the desktop has a tray
//! (not GNOME, whose extension shows the indicator), a floating capsule that never takes focus
//! (Windows, macOS, X11), and the app window. Windows are created on demand and dropped when
//! hidden, so they cost no memory while unused. Text insertion and the global shortcut also live
//! on this thread, as macOS requires.
//!
//! The look is the approved "Paper & Ink" canvas (design/*.dc.html): paper #F3EFE6, a white card,
//! ink #16130F, orange #F2541B, Bricolage Grotesque headings and Inter text (both bundled, SIL OFL).
//!
//! Other threads talk to it only through `invoke_from_event_loop`; without a display the calls are
//! no-ops and the agent runs headless.

use crate::agent::{Cmd, Msg};
use crate::autostart;
use crate::config::Config;
use crate::desktop::Desktop;
use crate::inject::{Delivered, Injector};
use crate::pill::model::{Bands, Event as PillEvent, Model as PillModel, NoticeKind};
use crate::pill::paint::{self, Target};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

mod markup;
use self::markup::*;
mod overlay;
pub use self::overlay::*;
mod delivery;
pub use self::delivery::*;
mod status;
pub use self::status::*;
mod history;
pub use self::history::*;
mod tray;
pub use self::tray::*;
mod settings;
pub use self::settings::*;
mod pill_theme;
pub use self::pill_theme::*;
mod keys;
use self::keys::*;
mod models;
use self::models::*;
mod cloud_page;
use self::cloud_page::*;
mod onboarding;
use self::onboarding::*;
mod snapshot;
mod meetings;
pub use self::meetings::refresh_meetings;
pub use self::snapshot::*;

#[derive(Default)]
struct UiState {
    tx: Option<Sender<Msg>>,
    desktop: Option<Desktop>,
    tray: Option<Tray>,
    /// The rows the tray menu shows now (a click arrives as an index into these).
    tray_items: Vec<crate::tray_menu::Item>,
    /// The speech models are loading.
    loading: bool,
    settings: Option<SettingsWindow>,
    overlay: Option<Overlay>,
    history: crate::history::History,
    history_rows: Rc<VecModel<HistoryRow>>,
    recent_rows: Rc<VecModel<HistoryRow>>,
    history_query: String,
    history_filter: i32,
    dict_rows: Rc<VecModel<DictRow>>,
    packs: Rc<VecModel<PackRow>>,
    lang_rows: Rc<VecModel<LangRow>>,
    home_rows: Rc<VecModel<LangRow>>,
    switch_rows: Rc<VecModel<LangRow>>,
    onb_langs: Rc<VecModel<LangRow>>,
    /// Language models chosen in setup's Pack step, fetched with the pack.
    onb_added: Vec<String>,
    dl_rows: Rc<VecModel<DlRow>>,
    mic_bars: Rc<VecModel<f32>>,
    cloud_rows: Rc<VecModel<CloudRow>>,
    /// Setup's microphone check: the open stream, its judge and the timer that polls it.
    mic: Option<(crate::miclevel::Meter, crate::miclevel::Guidance, slint::Timer)>,
    install_cancel: Option<voicio_models::Cancel>,
    /// The pack (tier index) being fetched, if the download is for a whole pack.
    install_tier: Option<usize>,
    /// The download was paused on purpose (its "cancelled" is not an error).
    install_paused: bool,
    state: String,
    models: String,
    health: Option<(String, String, String)>,
    /// The About page asked for a health check: show its answer there.
    health_asked: bool,
    overlay_visible: bool,
    pill: Option<Pill>,
    /// Runs once the pill's native window has been placed (the startup prewarm hides it then).
    after_placed: Option<Box<dyn FnOnce()>>,
    injector: Injector,
    hotkey: Option<crate::hotkey::Registration>,
}

thread_local! {
    static UI: RefCell<UiState> = RefCell::new(UiState::default());
    /// Set while the overlay's native window is being created, so the attribute hook can make
    /// exactly that window non-activating.
    static CREATING_OVERLAY: Cell<bool> = const { Cell::new(false) };
}

fn command(cmd: Cmd) {
    UI.with(|ui| {
        if let Some(tx) = &ui.borrow().tx {
            let _ = tx.send(Msg::Command(cmd));
        }
    });
}

/// Runs the UI event loop on the calling (main) thread until `quit()`. Errors without a display.
pub fn run(tx: Sender<Msg>, desktop: Desktop, shortcut: &str) -> Result<(), slint::PlatformError> {
    select_backend()?;
    // Lets the desktop match this window to io.github.voicio.Voicio.desktop (dock icon, grouping).
    let _ = slint::set_xdg_app_id("io.github.voicio.Voicio");
    // History must exist before the first dictation finishes: load it now that the UI thread is ours.
    UI.with(|ui| ui.borrow_mut().history = crate::history::History::load(crate::history::History::default_path(), Config::load().history_days));
    let hotkey = crate::hotkey::register(desktop, shortcut, tx.clone());
    UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        ui.tx = Some(tx);
        ui.hotkey = Some(hotkey);
        ui.desktop = Some(desktop);
    });
    if desktop.has_tray() {
        match Tray::new() {
            Ok(tray) => {
                tray.on_toggle(|| command(Cmd::Toggle));
                tray.on_pick(pick);
                UI.with(|ui| ui.borrow_mut().tray = Some(tray));
                refresh_now();
            }
            // No tray is not fatal: the pill, the shortcut and `voicio toggle` still work.
            Err(e) => eprintln!("voicio: no tray icon: {e}"),
        }
    }
    // GNOME's extension draws the pill itself, but the Slint one is its fallback: ready it too.
    if desktop.has_overlay() || (desktop == Desktop::Gnome && crate::desktop::wants_xwayland()) {
        prewarm_overlay();
    }
    slint::run_event_loop_until_quit()
}

/// X11 clients (here: XWayland) do not see GNOME's cursor setting, so libXcursor falls back to a
/// small default and the pointer shrinks over our windows. Hand it the desktop's own size and theme.
#[cfg(all(unix, not(target_os = "macos")))]
fn match_cursor_to_desktop() {
    let get = |key: &str| {
        std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", key]).output().ok()
            .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().trim_matches('\'').to_string())
    };
    if std::env::var_os("XCURSOR_SIZE").is_none() {
        if let Some(size) = get("cursor-size").filter(|s| s.parse::<u32>().is_ok()) {
            std::env::set_var("XCURSOR_SIZE", size); // before any other thread exists: still single threaded here
        }
    }
    if std::env::var_os("XCURSOR_THEME").is_none() {
        if let Some(theme) = get("cursor-theme").filter(|s| !s.is_empty()) {
            std::env::set_var("XCURSOR_THEME", theme);
        }
    }
}

/// The winit backend with a hook that makes the overlay a non-activating, always-on-top,
/// taskbar-less window, and (macOS) an accessory app with no Dock icon.
fn select_backend() -> Result<(), slint::PlatformError> {
    use slint::winit_030::winit;
    let selector = slint::BackendSelector::new().backend_name("winit".into()).with_winit_window_attributes_hook(
        |attributes: winit::window::WindowAttributes| {
            if !CREATING_OVERLAY.with(Cell::get) {
                return attributes;
            }
            let attributes = attributes
                .with_active(false)
                .with_window_level(winit::window::WindowLevel::AlwaysOnTop)
                .with_decorations(false)
                .with_resizable(false);
            #[cfg(all(unix, not(target_os = "macos")))]
            let attributes = {
                use winit::platform::x11::{WindowAttributesExtX11, WindowType};
                attributes.with_x11_window_type(vec![WindowType::Notification]).with_override_redirect(true)
            };
            #[cfg(windows)]
            let attributes = {
                use winit::platform::windows::WindowAttributesExtWindows;
                attributes.with_skip_taskbar(true)
            };
            attributes
        },
    );
    #[cfg(target_os = "macos")]
    let selector = {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        let mut builder = winit::event_loop::EventLoop::with_user_event();
        builder.with_activation_policy(ActivationPolicy::Accessory);
        selector.with_winit_event_loop_builder(builder)
    };
    // Native Wayland ignores always-on-top, no-focus and explicit position, so the pill would be an
    // ordinary window that opens behind others or steals focus. XWayland honours all three.
    // winit 0.30 no longer reads WINIT_UNIX_BACKEND; the backend must be chosen on the builder.
    #[cfg(all(unix, not(target_os = "macos")))]
    let selector = if crate::desktop::wants_xwayland() {
        use winit::platform::x11::EventLoopBuilderExtX11;
        match_cursor_to_desktop();
        let mut builder = winit::event_loop::EventLoop::with_user_event();
        builder.with_x11();
        selector.with_winit_event_loop_builder(builder)
    } else {
        selector
    };
    selector.select()
}

pub fn quit() {
    let _ = slint::quit_event_loop();
}

#[cfg(test)]
mod window_tests {
    use super::*;

    #[test]
    fn dictations_are_sorted_into_notes_lists_and_emails() {
        assert_eq!(kind_of("Call the bank at four."), "Note");
        assert_eq!(kind_of("• Bread\n• Coffee\n• Batteries"), "List");
        assert_eq!(kind_of("1. Bread\n2. Coffee"), "List");
        assert_eq!(kind_of("Hi Dana,\nThe draft looks good.\nThanks"), "Email");
        assert_eq!(kind_of("Hi there"), "Note", "a greeting alone is not an email");
    }

    #[test]
    fn history_is_grouped_by_day_and_filtered() {
        let day = 86_400;
        let now = 100 * day + 12 * 3600;
        let entries = [
            crate::history::Entry { at: now - 60, text: "• a\n• b".into(), ..Default::default() },
            crate::history::Entry { at: now - 120, text: "today".into(), ..Default::default() },
            crate::history::Entry { at: now - day, text: "yesterday".into(), ..Default::default() },
        ];
        let list: Vec<(usize, &crate::history::Entry)> = entries.iter().enumerate().collect();
        let rows = history_rows(&list, 0, now, 0);
        assert_eq!(rows.iter().map(|r| r.first).collect::<Vec<_>>(), [true, false, true]);
        assert_eq!(rows[0].day, "TODAY");
        assert_eq!(rows[2].day, "YESTERDAY");
        assert_eq!(rows[1].meta, "11:58 · 1 word");
        assert_eq!(history_rows(&list, 1, now, 0).len(), 2, "today");
        assert_eq!(history_rows(&list, 2, now, 0).len(), 1, "lists");
        assert_eq!(day_label(31, 100), "1 FEB"); // day 31 after 1 Jan 1970
    }

    #[test]
    fn a_captured_key_becomes_a_shortcut_string() {
        use slint::platform::Key;
        let f9 = SharedString::from(Key::F9);
        assert_eq!(shortcut_from_key(&f9, false, false, false, false), KeyCapture::Shortcut("F9".into()));
        assert_eq!(shortcut_from_key(" ", false, false, false, true), KeyCapture::Shortcut("Super+Space".into()));
        assert_eq!(shortcut_from_key("d", true, false, true, false), KeyCapture::Shortcut("Ctrl+Shift+D".into()));
        assert_eq!(shortcut_from_key("d", false, false, false, false), KeyCapture::Ignore, "a bare letter would type everywhere");
        assert_eq!(shortcut_from_key(&SharedString::from(Key::Control), true, false, false, false), KeyCapture::Ignore);
        assert_eq!(shortcut_from_key(&SharedString::from(Key::Escape), false, false, false, false), KeyCapture::Cancel);
        assert_eq!(key_label("Super+Space"), "Super + Space");
    }

    #[test]
    fn packs_show_real_sizes_and_model_first_language_rows() {
        let dir = std::path::Path::new("/nonexistent");
        let packs = pack_rows(dir, 1);
        assert_eq!(packs.iter().map(|p| p.name.to_string()).collect::<Vec<_>>(), ["Parakeet 110M · basic tidy-up", "Parakeet 110M + smart clean-up", "Parakeet 0.6B + smart clean-up"]);
        assert!(packs.iter().all(|p| !p.have && !p.get.is_empty()));
        assert!(packs[1].chip_sub.starts_with("Recommended"));
        let hindi = lang_row(dir, voicio_models::model("indic-hi").unwrap(), "", false, false);
        assert_eq!(hindi.name, "IndicConformer Hindi");
        assert_eq!(hindi.sub, "Hindi · by AI4Bharat");
    }
}
