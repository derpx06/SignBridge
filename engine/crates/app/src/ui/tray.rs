use super::*;
use crate::tray_menu::{self, Act, Item};
use crate::update;

/// Rebuilds the tray menu (and the recents the GNOME extension reads over D-Bus) from the current
/// state. Safe from any thread; cheap, so every state change just calls it.
pub fn refresh_tray() {
    let _ = slint::invoke_from_event_loop(refresh_now);
}

pub fn set_loading(on: bool) {
    let _ = slint::invoke_from_event_loop(move || {
        UI.with(|ui| ui.borrow_mut().loading = on);
        refresh_now();
    });
}

pub(super) fn refresh_now() {
    let history_on = Config::load().history_days > 0;
    UI.with(|ui| {
        let mut ui = ui.borrow_mut();
        // Privacy: with history off nothing dictated reaches a menu, and nothing is kept here.
        let recents: Vec<String> = if history_on {
            ui.history.search("").iter().take(tray_menu::RECENT_MAX).map(|(_, e)| e.text.clone()).collect()
        } else {
            Vec::new()
        };
        tray_menu::publish_recents(recents.clone());
        let input = tray_menu::Input {
            state: ui.state.clone(),
            loading: ui.loading,
            problem: ui.health.as_ref().map(|h| h.0.clone()),
            paused: tray_menu::paused(),
            meeting: tray_menu::meeting(),
            history_on,
            recents,
            version: update::CURRENT.to_string(),
            update: update::state(),
        };
        let status = tray_menu::status(&input);
        let items = tray_menu::build(&input);
        if let Some(tray) = &ui.tray {
            tray.set_state(status.icon().into());
            tray.set_tip(format!("Voicio: {}", status.label()).into());
            // Split at the separators: group n of the Slint menu is the n-th run of rows between them.
            let mut groups: Vec<Vec<TrayItem>> = vec![Vec::new()];
            for (id, it) in items.iter().enumerate() {
                match it {
                    Item::Sep => groups.push(Vec::new()),
                    Item::Info(t) => groups.last_mut().expect("one group").push(TrayItem { id: id as i32, title: label(t).into(), enabled: false }),
                    Item::Action { title, enabled, .. } => groups.last_mut().expect("one group").push(TrayItem { id: id as i32, title: label(title).into(), enabled: *enabled }),
                }
            }
            groups.resize(6, Vec::new()); // build() never makes more than five separators (tested)
            let mut g = groups.into_iter().map(|g| ModelRc::new(VecModel::from(g)));
            tray.set_g0(g.next().unwrap());
            tray.set_g1(g.next().unwrap());
            tray.set_g2(g.next().unwrap());
            tray.set_g3(g.next().unwrap());
            tray.set_g4(g.next().unwrap());
            tray.set_g5(g.next().unwrap());
        }
        ui.tray_items = items;
    });
}

/// Menu toolkits treat `_` (GTK/D-Bus menus) and `&` (Windows) as mnemonic markers; dictated text has both.
fn label(text: &str) -> String {
    if cfg!(windows) {
        text.replace('&', "&&")
    } else if cfg!(all(unix, not(target_os = "macos"))) {
        text.replace('_', "__")
    } else {
        text.to_string()
    }
}

/// A click on row `index` of the menu `refresh_now` last built.
pub(super) fn pick(index: i32) {
    let Some(Item::Action { act, enabled: true, .. }) = UI.with(|ui| ui.borrow().tray_items.get(index as usize).cloned()) else { return };
    match act {
        Act::Toggle => command(Cmd::Toggle),
        Act::Cancel => command(Cmd::Cancel),
        Act::CopyLast => command(Cmd::CopyRecent(0)),
        Act::CopyRecent(n) => command(Cmd::CopyRecent(n)),
        Act::OpenWindow => command(Cmd::OpenSettings),
        Act::OpenHistory => command(Cmd::OpenPage(Page::History)),
        Act::OpenSettings => command(Cmd::OpenPage(Page::Settings)),
        Act::Pause => command(Cmd::Pause(true)),
        Act::Resume => command(Cmd::Pause(false)),
        Act::CheckNow => update::spawn_check(true),
        Act::ReleaseNotes(url) => open_url(&url),
        Act::Meeting => command(Cmd::Meeting),
        Act::OpenMeetings => command(Cmd::OpenPage(Page::Meetings)),
        Act::Quit => command(Cmd::Quit),
    }
}

/// Puts a dictation on the clipboard (the same clipboard helper the delivery path uses).
pub fn copy_text(text: String) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Err(e) = UI.with(|ui| ui.borrow_mut().injector.copy(&text)) {
            eprintln!("voicio: could not copy: {e}");
        }
    });
}
