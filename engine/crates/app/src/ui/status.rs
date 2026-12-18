use super::*;

pub fn set_state(state: &'static str) {
    let _ = slint::invoke_from_event_loop(move || {
        UI.with(|ui| {
            let mut ui = ui.borrow_mut();
            ui.state = state.to_string();
            if let Some(window) = &ui.settings {
                window.set_state(state.into());
            }
        });
        refresh_now();
    });
}

/// The banner's button: ask the desktop again for whichever permission is missing.
pub(super) fn health_act() {
    use crate::health::Action;
    let label = UI.with(|ui| ui.borrow().health.as_ref().map(|h| h.2.clone())).unwrap_or_default();
    if label == Action::AskShortcut.label() {
        if let Some(tx) = UI.with(|ui| ui.borrow().tx.clone()) {
            crate::hotkey::retry(&Config::load().shortcut, tx);
        }
    } else if label == Action::AskTyping.label() {
        #[cfg(target_os = "linux")]
        crate::typing::type_async(String::new(), |result| {
            if let Err(e) = result {
                eprintln!("voicio: typing permission: {e}");
            }
            command(Cmd::Recheck);
        });
    }
}

pub fn set_health(issue: Option<(String, String, String)>) {
    let _ = slint::invoke_from_event_loop(move || {
        UI.with(|ui| {
            let mut ui = ui.borrow_mut();
            if let Some(window) = &ui.settings {
                window.set_health_problem(issue.as_ref().map(|i| i.0.as_str()).unwrap_or("").into());
                window.set_health_fix(issue.as_ref().map(|i| i.1.as_str()).unwrap_or("").into());
                window.set_health_action(issue.as_ref().map(|i| i.2.as_str()).unwrap_or("").into());
                if ui.health_asked {
                    window.set_health_note(match &issue {
                        Some(i) => format!("{} {}", i.0, i.1),
                        None => "All good: the microphone, shortcut, typing and models check out.".into(),
                    }.into());
                }
            }
            ui.health_asked = false;
            ui.health = issue;
        });
        refresh_now();
    });
}

pub fn set_models(line: String) {
    let _ = slint::invoke_from_event_loop(move || {
        UI.with(|ui| {
            let mut ui = ui.borrow_mut();
            if let Some(window) = &ui.settings {
                window.set_models(line.clone().into());
            }
            ui.models = line;
        })
    });
}
