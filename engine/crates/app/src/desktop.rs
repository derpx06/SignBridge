//! Which desktop we run on decides how the hotkey, live text and final text are delivered.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Desktop {
    /// GNOME Shell: the Voicio extension owns hotkey, live preedit and text insertion (D-Bus).
    Gnome,
    /// Other Wayland compositors (KDE Plasma, Hyprland, Sway, ...): XDG-portal shortcut, final text
    /// via the clipboard (Wayland forbids synthetic typing without a compositor-specific protocol).
    Wayland,
    /// X11 sessions: native hotkey, overlay, synthetic typing.
    X11,
    Windows,
    MacOs,
}

/// Whether the app should run on X11 through XWayland.
///
/// It must on most Wayland desktops: the pill needs always-on-top, no focus and an exact position,
/// which native Wayland does not give. On GNOME the Voicio extension draws the pill instead, so the
/// agent can stay on native Wayland, which gives the settings window the real cursor size, sharp
/// fractional scaling and a proper app id. Decided once: the backend cannot change while running.
pub fn wants_xwayland() -> bool {
    static CHOICE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CHOICE.get_or_init(|| {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let display = std::env::var_os("DISPLAY").is_some();
        let gnome = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|p| p.eq_ignore_ascii_case("GNOME")));
        decide_xwayland(wayland, display, gnome && extension_enabled())
    })
}

/// Pure rule: XWayland only on Wayland with an X display, unless the GNOME extension owns the pill.
fn decide_xwayland(wayland: bool, display: bool, extension_owns_pill: bool) -> bool {
    wayland && display && !extension_owns_pill
}

/// Where the recording pill is drawn (the last two are "no real pill": a notification, or nothing).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PillBackend {
    GnomeExtension,
    XWayland,
    X11,
    Win,
    Mac,
    Notification,
    None,
}

impl PillBackend {
    pub fn name(self) -> &'static str {
        match self {
            PillBackend::GnomeExtension => "gnome-extension",
            PillBackend::XWayland => "xwayland",
            PillBackend::X11 => "x11",
            PillBackend::Win => "win",
            PillBackend::Mac => "mac",
            PillBackend::Notification => "notification",
            PillBackend::None => "none",
        }
    }
}

/// What the GNOME extension's capsule is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ExtPill {
    /// No extension that draws a pill (not loaded, not attached, or the agent draws instead).
    Absent,
    /// It draws the pill (and, if it can, has confirmed that).
    Showing,
    /// It draws the pill but did not confirm it is on screen: treat it as broken for this dictation.
    Missing,
}

#[derive(Clone, Copy, Debug)]
pub struct PillEnv {
    pub desktop: Desktop,
    pub wayland_session: bool,
    pub display: bool,
    /// The app itself runs on X11 (see `wants_xwayland`): only then can it draw a focus-free overlay on Wayland.
    pub xwayland_backend: bool,
    pub ext: ExtPill,
    pub notifications: bool,
}

/// Pure rule: the first backend that can show a pill, then a notification, then nothing.
pub fn pick_pill_backend(e: &PillEnv) -> PillBackend {
    match e.desktop {
        Desktop::Windows => return PillBackend::Win,
        Desktop::MacOs => return PillBackend::Mac,
        _ => {}
    }
    if e.desktop == Desktop::Gnome && e.ext == ExtPill::Showing {
        return PillBackend::GnomeExtension;
    }
    if e.display && (e.xwayland_backend || !e.wayland_session) {
        return if e.wayland_session { PillBackend::XWayland } else { PillBackend::X11 };
    }
    if e.notifications { PillBackend::Notification } else { PillBackend::None }
}

/// The environment's side of `PillEnv`; the caller knows the extension's state.
pub fn pill_env(desktop: Desktop, ext: ExtPill) -> PillEnv {
    PillEnv {
        desktop,
        wayland_session: std::env::var_os("WAYLAND_DISPLAY").is_some(),
        display: std::env::var_os("DISPLAY").is_some(),
        xwayland_backend: wants_xwayland(),
        ext,
        notifications: cfg!(target_os = "linux") && std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some_and(|v| !v.is_empty()),
    }
}

const EXTENSION_UUID: &str = "voicio@derpx06.github.io";

/// Is the Voicio GNOME extension loaded and running right now? Only then does it draw the pill, so
/// only then can the app skip its own. (Enabled is not enough: a freshly installed extension is
/// unknown to the running shell until the next login, and until then nothing would draw a pill.)
#[cfg(target_os = "linux")]
pub fn extension_enabled() -> bool {
    std::process::Command::new("gnome-extensions").args(["info", EXTENSION_UUID]).output().ok()
        .filter(|o| o.status.success())
        .is_some_and(|o| info_says_active(&String::from_utf8_lossy(&o.stdout)))
}

#[cfg(not(target_os = "linux"))]
pub fn extension_enabled() -> bool {
    false
}

/// Pure rule over `gnome-extensions info` output.
#[allow(dead_code)]
fn info_says_active(info: &str) -> bool {
    info.lines().any(|l| l.trim().eq_ignore_ascii_case("state: active"))
}

impl Desktop {
    pub fn detect() -> Desktop {
        if cfg!(windows) {
            Desktop::Windows
        } else if cfg!(target_os = "macos") {
            Desktop::MacOs
        } else if std::env::var("XDG_CURRENT_DESKTOP")
            .is_ok_and(|d| d.split(':').any(|p| p.eq_ignore_ascii_case("GNOME")))
        {
            Desktop::Gnome
        } else if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            Desktop::Wayland
        } else {
            Desktop::X11
        }
    }

    /// Voicio draws its own tray icon, except on GNOME where the extension's panel indicator is the
    /// menu. Stock GNOME has no tray, so without the extension it is only a best effort there
    /// (an AppIndicator extension would show it; otherwise `ui::run` logs that there is none).
    pub fn has_tray(self) -> bool {
        self != Desktop::Gnome || !extension_enabled()
    }

    /// A floating "listening" pill that never takes focus. Native Wayland cannot place one without
    /// layer-shell (winit has none), so Wayland sessions draw it through XWayland where available.
    pub fn has_overlay(self) -> bool {
        match self {
            Desktop::X11 | Desktop::Windows | Desktop::MacOs => true,
            Desktop::Wayland => std::env::var_os("DISPLAY").is_some(),
            Desktop::Gnome => false, // the extension draws it; see Frontend::pill for the fallback
        }
    }

    /// Final text is typed as keystrokes; otherwise it goes to the clipboard.
    pub fn types_text(self) -> bool {
        matches!(self, Desktop::X11 | Desktop::Windows | Desktop::MacOs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gnome_with_the_extension_stays_on_native_wayland() {
        assert!(!decide_xwayland(true, true, true));
        assert!(decide_xwayland(true, true, false)); // KDE, Sway, or GNOME without the extension
        assert!(!decide_xwayland(true, false, false)); // pure Wayland
        assert!(!decide_xwayland(false, true, false)); // an X11 session is simply X11
    }

    fn env(desktop: Desktop, wayland: bool, display: bool, xwl: bool, ext: ExtPill) -> PillEnv {
        PillEnv { desktop, wayland_session: wayland, display, xwayland_backend: xwl, ext, notifications: true }
    }

    #[test]
    fn the_pill_backend_table() {
        use ExtPill::*;
        use PillBackend as B;
        let g = Desktop::Gnome;
        // GNOME: the extension when it shows, else an overlay if the app runs on X11, else a notification
        assert_eq!(pick_pill_backend(&env(g, true, true, false, Showing)), B::GnomeExtension);
        assert_eq!(pick_pill_backend(&env(g, true, true, false, Missing)), B::Notification); // native Wayland app: no overlay
        assert_eq!(pick_pill_backend(&env(g, true, true, true, Missing)), B::XWayland);
        assert_eq!(pick_pill_backend(&env(g, true, true, true, Absent)), B::XWayland);
        assert_eq!(pick_pill_backend(&env(g, true, false, false, Absent)), B::Notification);
        assert_eq!(pick_pill_backend(&env(g, false, true, false, Absent)), B::X11); // GNOME on Xorg
        assert_eq!(pick_pill_backend(&env(g, false, true, false, Showing)), B::GnomeExtension);
        // other Wayland compositors
        assert_eq!(pick_pill_backend(&env(Desktop::Wayland, true, true, true, Absent)), B::XWayland);
        assert_eq!(pick_pill_backend(&env(Desktop::Wayland, true, false, false, Absent)), B::Notification);
        assert_eq!(pick_pill_backend(&env(Desktop::Wayland, true, true, false, Showing)), B::Notification); // the extension is GNOME-only
        // X11, Windows, macOS
        assert_eq!(pick_pill_backend(&env(Desktop::X11, false, true, false, Absent)), B::X11);
        assert_eq!(pick_pill_backend(&env(Desktop::Windows, false, false, false, Absent)), B::Win);
        assert_eq!(pick_pill_backend(&env(Desktop::MacOs, false, false, false, Absent)), B::Mac);
        // nothing at all
        let mut none = env(g, true, false, false, Absent);
        none.notifications = false;
        assert_eq!(pick_pill_backend(&none), B::None);
    }

    #[test]
    fn only_a_running_extension_takes_over_the_pill() {
        assert!(info_says_active("voicio@derpx06.github.io\n  Name: Voicio\n  Enabled: Yes\n  State: ACTIVE\n"));
        assert!(!info_says_active("  Enabled: Yes\n  State: INITIALIZED\n")); // installed, not loaded until the next login
        assert!(!info_says_active("  Enabled: Yes\n  State: ERROR\n"));
        assert!(!info_says_active(""));
    }
}
