//! `voicio doctor`: a plain-text health report that works without the agent running. It names
//! what works, what does not and why, and contains no audio and no dictated text, so it is safe
//! to paste into a bug report.

use crate::config::Config;
use crate::desktop::Desktop;
use cpal::traits::{DeviceTrait, HostTrait};
use std::path::Path;
#[cfg(target_os = "linux")]
use std::process::Command;

/// Where the status menu (status, recent dictations, start/stop) lives on this desktop.
fn tray_status(desktop: Desktop) -> String {
    #[cfg(target_os = "linux")]
    {
        let watcher = zbus::blocking::Connection::session()
            .ok()
            .and_then(|c| zbus::blocking::fdo::DBusProxy::new(&c).ok())
            .and_then(|p| p.name_has_owner("org.kde.StatusNotifierWatcher".try_into().ok()?).ok())
            .unwrap_or(false);
        if desktop == Desktop::Gnome && crate::desktop::extension_enabled() {
            "the Voicio GNOME extension's panel indicator".into()
        } else if watcher {
            "tray icon (a StatusNotifier host is running)".into()
        } else if desktop == Desktop::Gnome {
            "none: stock GNOME has no tray; enable the Voicio GNOME extension (or an AppIndicator extension) for the menu".into()
        } else {
            "none: no StatusNotifier host is running, so no tray icon is shown (the pill and `voicio toggle` still work)".into()
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = desktop;
        if cfg!(windows) { "notification-area icon".into() } else { "menu bar item".into() }
    }
}

pub fn run() {
    let config = Config::load();
    let desktop = Desktop::detect();
    println!("Voicio {} doctor", env!("CARGO_PKG_VERSION"));
    println!("system:   {} {}", std::env::consts::OS, std::env::consts::ARCH);
    println!("desktop:  {desktop:?}");
    #[cfg(target_os = "linux")]
    linux_session();
    let mut steps: Vec<String> = Vec::new();
    match crate::instance::send("status") {
        Ok(status) => println!("agent:    running ({status})"),
        Err(_) => {
            println!("agent:    not running");
            steps.push("Start the agent: run `voicio` (or log out and in; it starts with your session).".into());
        }
    }
    microphone(&mut steps);
    models(&config, &mut steps);
    println!("shortcut: {}", config.shortcut);
    #[cfg(target_os = "linux")]
    if desktop != Desktop::Gnome {
        print!("{}", bindings_help(&config.shortcut));
    }
    #[cfg(target_os = "linux")]
    typing(desktop, &mut steps);
    println!("overlay:  {}", overlay_status(desktop));
    println!("tray:     {}", tray_status(desktop));
    pill_backend(desktop, &mut steps);
    if steps.is_empty() {
        println!("\nAll good: nothing to fix.");
    } else {
        println!("\nNext steps:");
        for (i, step) in steps.iter().enumerate() {
            println!("  {}. {step}", i + 1);
        }
    }
}

/// The pill backend this session would pick, and what to do when it is only a notification or nothing.
fn pill_backend(desktop: Desktop, steps: &mut Vec<String>) {
    use crate::desktop::{ExtPill, PillBackend};
    let ext = if desktop == Desktop::Gnome && crate::desktop::extension_enabled() { ExtPill::Showing } else { ExtPill::Absent };
    let backend = crate::desktop::pick_pill_backend(&crate::desktop::pill_env(desktop, ext));
    println!("pill:     {}{}", backend.name(), if backend == PillBackend::GnomeExtension { " (the extension draws it; a missing capsule makes the agent fall back to a notification)" } else { "" });
    if let Some(i) = crate::health::pill_issue(desktop, backend) {
        println!("          {}", i.problem);
        steps.push(i.fix);
    }
}

/// Says which pill will actually show, and why there may be none (dictation works either way).
fn overlay_status(desktop: Desktop) -> &'static str {
    let xwayland = crate::desktop::wants_xwayland();
    match desktop {
        Desktop::Gnome if xwayland => "GNOME extension pill when it is active (see above), otherwise a floating pill through XWayland",
        Desktop::Gnome => "GNOME extension pill (the app runs on native Wayland: sharp window, real cursor); if the extension is not loaded there is no pill, log out and in once",
        Desktop::Wayland if xwayland => "floating pill through XWayland (native Wayland cannot keep a window on top without focus)",
        Desktop::Wayland => "none: Wayland without XWayland has no focus-free overlay; dictation still works",
        _ => "floating pill",
    }
}

#[cfg(target_os = "linux")]
fn linux_session() {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| "-".into());
    println!(
        "session:  type={} wayland={} x11={} desktop-env={}",
        var("XDG_SESSION_TYPE"),
        var("WAYLAND_DISPLAY"),
        var("DISPLAY"),
        var("XDG_CURRENT_DESKTOP")
    );
}

fn microphone(steps: &mut Vec<String>) {
    let host = cpal::default_host();
    match host.default_input_device() {
        None => {
            println!("mic:      NO INPUT DEVICE FOUND. Plug in or enable a microphone.");
            steps.push("No microphone found: plug one in or enable it in the sound settings, then run `voicio doctor` again.".into());
        }
        Some(device) => {
            let name = device.description().map(|d| d.name().to_string()).unwrap_or_else(|_| "unknown".into());
            // Reading the format would open the microphone, which makes a Bluetooth headset drop to phone
            // quality for a moment: the doctor only looks, it never opens the input.
            println!("mic:      {name} (the system default input; not opened by this check)");
        }
    }
}

fn models(config: &Config, steps: &mut Vec<String>) {
    let dir = config.models_dir();
    println!("models:   {}", dir.display());
    for (label, path) in [
        ("voice detection", "silero_vad.onnx"),
        ("speech (Parakeet 110M)", "sherpa-onnx-nemo-parakeet_tdt_transducer_110m-en-36000-int8"),
        ("cleanup (S1-mini)", "s1-mini/s1-mini-q4_k_m.gguf"),
    ] {
        let full = dir.join(path);
        let state = match size_mb(&full) {
            Some(mb) => format!("ok, {mb:.0} MB"),
            None => {
                steps.push(format!("The {label} model is missing: run `voicio settings`, open Models and press \"Get what I need\" (one download, then it works offline)."));
                "MISSING".into()
            }
        };
        println!("          {label:<24} {state}");
    }
    // The model that will actually recognise speech, and what that means for clean-up.
    match config.chosen_speech() {
        Some(m) => println!("speech:   {} ({}) in use, chosen in Models", m.name, m.languages),
        None => println!("speech:   Parakeet 110M (English), the default"),
    }
    if let Some(note) = config.speech_lang_note() {
        println!("          note: {note}");
        steps.push(format!("{note}. To dictate English, choose the English model in `voicio settings` > Models, or set the language to English."));
    }
    if !config.speech_pack.is_empty() && config.chosen_speech().is_none() {
        println!("          note: the chosen pack \"{}\" is not installed, so the English model is used", config.speech_pack);
        steps.push(format!("The speech pack \"{}\" is chosen but not installed: install it in Models, or clear the choice.", config.speech_pack));
    }
    let worker = config
        .worker_path
        .clone()
        .or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join(worker_name()))));
    match worker {
        Some(p) if p.is_file() => println!("worker:   {}", p.display()),
        Some(p) => {
            println!("worker:   MISSING ({})", p.display());
            steps.push("The speech worker `voicio-engine` is missing next to `voicio`: reinstall Voicio.".into());
        }
        None => println!("worker:   unknown"),
    }
}

fn worker_name() -> &'static str {
    if cfg!(windows) { "voicio-engine.exe" } else { "voicio-engine" }
}

/// Size of a file, or the total size of a directory tree.
fn size_mb(path: &Path) -> Option<f64> {
    fn bytes(p: &Path) -> u64 {
        match std::fs::metadata(p) {
            Ok(m) if m.is_dir() => std::fs::read_dir(p).map(|d| d.flatten().map(|e| bytes(&e.path())).sum()).unwrap_or(0),
            Ok(m) => m.len(),
            Err(_) => 0,
        }
    }
    path.exists().then(|| bytes(path) as f64 / 1_048_576.0)
}

#[cfg(target_os = "linux")]
fn typing(desktop: Desktop, steps: &mut Vec<String>) {
    let have = |tool: &str| Command::new("sh").args(["-c", &format!("command -v {tool}")]).output().is_ok_and(|o| o.status.success());
    println!("typing:");
    match desktop {
        Desktop::Gnome => {
            let ext = Command::new("gnome-extensions").args(["info", "voicio@derpx06.github.io"]).output();
            let state = ext
                .ok()
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .and_then(|t| t.lines().find_map(|l| l.trim().strip_prefix("State:").map(|s| s.trim().to_string())))
                .unwrap_or_else(|| "not installed".into());
            println!("          GNOME extension       {state}{}", if state == "ACTIVE" { "" } else { "  <- needed to type; log out and in after installing" });
            if state != "ACTIVE" {
                steps.push(if state == "not installed" {
                    "Install the GNOME extension (see the install script), then log out and in.".into()
                } else {
                    "Enable the extension: `gnome-extensions enable voicio@derpx06.github.io`, then log out and in once.".to_string()
                });
            }
        }
        Desktop::Wayland => {
            println!("          wtype                 {}", if have("wtype") { "found" } else { "not found (Sway/Hyprland: install wtype; KDE types through the portal prompt)" });
            if !have("wtype") {
                steps.push("Sway/Hyprland: install `wtype` so Voicio can type without a permission prompt (KDE: allow the portal prompt).".into());
            }
        }
        _ => {}
    }
    println!("          xdotool / XWayland    {}", if std::env::var_os("DISPLAY").is_some() { "display present" } else { "no X display" });
    let clip = have("wl-copy") || have("xclip");
    println!("          clipboard (wl-copy)   {}", if clip { "found" } else { "not found" });
    if !clip {
        steps.push("Install `wl-clipboard` (Wayland) or `xclip` (X11): it is the fallback when typing fails.".into());
    }
}

/// Ready-to-paste bindings for desktops without a shortcut Voicio can own (the portal may refuse).
#[cfg(target_os = "linux")]
fn bindings_help(shortcut: &str) -> String {
    let parts: Vec<String> = shortcut.split('+').map(|p| p.trim().to_string()).collect();
    let (key, mods) = parts.split_last().map(|(k, m)| (k.to_ascii_lowercase(), m.to_vec())).unwrap_or_default();
    let sway: Vec<String> = mods.iter().map(|m| match m.to_ascii_lowercase().as_str() {
        "super" | "meta" | "win" => "Mod4".into(),
        "ctrl" | "control" => "Ctrl".into(),
        other => other[..1].to_ascii_uppercase() + &other[1..],
    }).chain([key.clone()]).collect();
    let hypr: Vec<String> = mods.iter().map(|m| match m.to_ascii_lowercase().as_str() {
        "super" | "meta" | "win" => "SUPER".into(),
        "ctrl" | "control" => "CTRL".into(),
        other => other.to_ascii_uppercase(),
    }).collect();
    format!(
        "          if the shortcut does not work, bind `voicio toggle` in your desktop:\n\
         \x20           sway/i3:   bindsym {} exec voicio toggle\n\
         \x20           Hyprland:  bind = {}, {key}, exec, voicio toggle\n\
         \x20           KDE:       System Settings > Keyboard > Shortcuts > Add Command: `voicio toggle`, then assign {shortcut}\n",
        sway.join("+"),
        hypr.join(" ")
    )
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn bindings_cover_sway_and_hyprland() {
        let t = super::bindings_help("Super+Alt+Space");
        assert!(t.contains("bindsym Mod4+Alt+space exec voicio toggle"));
        assert!(t.contains("bind = SUPER ALT, space, exec, voicio toggle"));
    }
}
