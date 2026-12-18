use super::*;

/// "Super+Space" for people: "Super + Space".
pub(super) fn key_label(shortcut: &str) -> String {
    shortcut.split('+').map(str::trim).collect::<Vec<_>>().join(" + ")
}

#[derive(Debug, PartialEq)]
pub(super) enum KeyCapture {
    /// A modifier on its own: keep listening.
    Ignore,
    /// Escape: stop listening, change nothing.
    Cancel,
    Shortcut(String),
}

/// Turns one key press in the window into a shortcut string `global-hotkey` and the portal accept.
pub(super) fn shortcut_from_key(text: &str, ctrl: bool, alt: bool, shift: bool, meta: bool) -> KeyCapture {
    use slint::platform::Key;
    let named: &[(Key, &str)] = &[
        (Key::F1, "F1"), (Key::F2, "F2"), (Key::F3, "F3"), (Key::F4, "F4"), (Key::F5, "F5"), (Key::F6, "F6"),
        (Key::F7, "F7"), (Key::F8, "F8"), (Key::F9, "F9"), (Key::F10, "F10"), (Key::F11, "F11"), (Key::F12, "F12"),
        (Key::F13, "F13"), (Key::F14, "F14"), (Key::F15, "F15"), (Key::F16, "F16"), (Key::F17, "F17"), (Key::F18, "F18"),
        (Key::F19, "F19"), (Key::F20, "F20"), (Key::F21, "F21"), (Key::F22, "F22"), (Key::F23, "F23"), (Key::F24, "F24"),
        (Key::Insert, "Insert"), (Key::Delete, "Delete"), (Key::Home, "Home"), (Key::End, "End"),
        (Key::PageUp, "PageUp"), (Key::PageDown, "PageDown"), (Key::Pause, "Pause"), (Key::ScrollLock, "ScrollLock"),
        (Key::Return, "Enter"), (Key::Tab, "Tab"), (Key::Backspace, "Backspace"),
        (Key::UpArrow, "ArrowUp"), (Key::DownArrow, "ArrowDown"), (Key::LeftArrow, "ArrowLeft"), (Key::RightArrow, "ArrowRight"),
    ];
    let modifiers = [Key::Control, Key::ControlR, Key::Shift, Key::ShiftR, Key::Alt, Key::AltGr, Key::Meta, Key::MetaR, Key::CapsLock];
    let is = |k: Key| text == SharedString::from(k).as_str();
    if text.is_empty() || modifiers.iter().any(|k| is(*k)) {
        return KeyCapture::Ignore;
    }
    if is(Key::Escape) {
        return KeyCapture::Cancel;
    }
    let key = if let Some((_, name)) = named.iter().find(|(k, _)| is(*k)) {
        name.to_string()
    } else if text == " " {
        "Space".into()
    } else {
        let c = text.chars().next().unwrap_or(' ');
        if !c.is_ascii_graphic() {
            return KeyCapture::Ignore;
        }
        c.to_ascii_uppercase().to_string()
    };
    // A bare letter or digit would type into every app: require a modifier for those.
    let plain = key.len() == 1 || key == "Space" || key == "Enter" || key == "Tab" || key == "Backspace";
    if plain && !(ctrl || alt || meta) {
        return KeyCapture::Ignore;
    }
    let mut parts = Vec::new();
    if ctrl {
        parts.push("Ctrl");
    }
    if alt {
        parts.push("Alt");
    }
    if shift {
        parts.push("Shift");
    }
    if meta {
        parts.push("Super");
    }
    parts.push(&key);
    KeyCapture::Shortcut(parts.join("+"))
}

/// Saves the new talk key and binds it: at once where Voicio registers keys itself, through the
/// desktop's shortcut service elsewhere (which may need Voicio to start again).
pub(super) fn rebind(w: &SettingsWindow, shortcut: &str) {
    let mut config = Config::load();
    if config.shortcut == shortcut {
        return;
    }
    config.shortcut = shortcut.to_string();
    w.set_key_label(key_label(shortcut).into());
    let note = UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        let (Some(desktop), Some(tx)) = (ui.desktop, ui.tx.clone()) else { return String::new() };
        match desktop {
            Desktop::X11 | Desktop::Windows | Desktop::MacOs => {
                ui.hotkey = None; // drop the old registration first, or the new one is refused
                let registration = crate::hotkey::register(desktop, shortcut, tx);
                let ok = !matches!(registration, crate::hotkey::Registration::None);
                ui.hotkey = Some(registration);
                if ok { String::new() } else { format!("{} could not be used. Try another key.", key_label(shortcut)) }
            }
            _ => {
                // The portal session swaps to the new key at once (press and release both work).
                crate::hotkey::retry(shortcut, tx);
                String::new()
            }
        }
    });
    w.set_key_note(note.into());
    save_and_reload(config, "the talk key");
}

// ---- Packs and models -----------------------------------------------------------------------------
